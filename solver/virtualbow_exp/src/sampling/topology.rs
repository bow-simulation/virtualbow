use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

use super::{LEFT, RIGHT};

// The topology of the layers, as the builder puts it together from their extents. It becomes
// part of the sampled limb geometry, which is where it is described and accessed.
pub(super) struct Topology {
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
    pub surfaces: Vec<Surface>,
    pub faces: Vec<Face>,
    pub shells: Vec<Vec<usize>>,    // For every layer, the faces that enclose it
}

// A point at which edges meet: where a layer boundary crosses one side of a cross section.
// Vertices can be shared by geometrically adjacent layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Vertex {
    pub section: usize,     // Index of the cross section
    pub boundary: usize,    // Index of the layer boundary
    pub side: usize,        // Side of the limb, LEFT or RIGHT
}

// A curve between two vertices
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Edge {
    pub start: usize,       // Index of the vertex the edge begins at
    pub end: usize,         // Index of the vertex the edge ends at
    pub kind: EdgeKind,     // The geometrical feature the edge runs along
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EdgeKind {
    Width,                                   // Straight across a cross section, from the right side to the left
    Height,                                  // Straight through a layer at a cross section, from its back to its belly
    Rail { boundary: usize, side: usize },   // Along the limb, from the root toward the tip, on a layer boundary on one side
}

// The surface that a face lies on.
//
// Every surface has a positive side, the one its normal points to. A face records whether it points out of its solid toward that side,
// which is how two layers can share a surface from opposite sides. Whatever builds the actual surfaces has to give them normals that
// point to the sides stated here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    Boundary(usize),                                   // A layer boundary across the width, positive toward the belly
    Side { back: usize, belly: usize, side: usize },   // Enclosed between two boundaries on one side, positive toward the left
    Section(usize),                                    // The plane of the cross section at the given index, positive toward the limb root
}

// An edge as it occurs in the loop around a face
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrientedEdge {
    pub edge: usize,        // Index of the edge
    pub forward: bool,      // Whether the edge rund from start to end or the other way around
}

// A part of a surface, bounded by a closed loop of edges.
//
// The loop of a face along the limb follows the rail edges on one side of it toward the tip
// and those on the other side back toward the root, and is closed at either end by a
// straight edge across the cross section, unless the layer tapers out there. A face on a
// cross section closes a layer at one end and is bounded by exactly four straight edges.
//
// Where two layers touch, each has a face of its own on the interface. The two are twins:
// on the same surface and bounded by the same edges, with loops that run opposite ways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    pub surface: usize,             // Index of the surface the face lies on
    pub positive: bool,             // Whether the face points out of its solid toward the positive side of the surface
    pub edges: Vec<OrientedEdge>,   // The edge loop around the face, counterclockwise as seen from outside the solid
}

impl Topology {
    // Builds the topology of the layers with the given extents, with one closed shell of
    // faces for each
    pub fn new(extents: &[LayerExtent]) -> Self {
        let mut builder = Builder::new(extents);
        for layer in 0..extents.len() {
            builder.add_solid(layer);
        }

        builder.topology
    }
}

// Where a layer begins and ends among the sections, and whether it tapers out there. This
// is all that building the topology needs to know about a layer, so that it depends on
// neither the bow model nor the sampled points. Afterwards the tapering shows in whether
// the layer has a cap at an end.
pub(super) struct LayerExtent {
    range: Range<usize>,    // Range of sections that the layer spans
    tapered_start: bool,    // Whether the start tapers to a height of zero
    tapered_end: bool,      // Whether the end tapers to a height of zero
}

impl LayerExtent {
    pub(super) fn new(range: Range<usize>, tapered_start: bool, tapered_end: bool) -> Self {
        Self {
            range,
            tapered_start,
            tapered_end,
        }
    }

    // Whether the layer inclusively spans the sections from `from` to `to`, counting zero height at taper
    fn covers(&self, from: usize, to: usize) -> bool {
        self.range.start <= from && to < self.range.end
    }

    // Whether the layer has a positive height at the given section, which is not the
    // case outside of its range and at an end of the range if it tapers out.
    fn positive_at(&self, section: usize) -> bool {
        self.range.contains(&section)
            && !(section == self.range.start && self.tapered_start)
            && !(section == self.range.end - 1 && self.tapered_end)
    }
}

// Builds the topology one solid at a time, adding every vertex, edge and surface only the
// first time it is asked for, so that later layers find and reuse what earlier ones made
struct Builder<'a> {
    extents: &'a [LayerExtent],
    spans: Vec<(usize, usize)>,
    canonical: Vec<Vec<usize>>,
    topology: Topology,
    vertex_index: HashMap<Vertex, usize>,
    edge_index: HashMap<Edge, usize>,
    surface_index: HashMap<Surface, usize>,
}

impl<'a> Builder<'a> {
    fn new(extents: &'a [LayerExtent]) -> Self {
        let n_boundaries = extents.len() + 1;

        // Section indices at which a layer begins or ends, without duplicates
        let mut indices: Vec<usize> = extents.iter().flat_map(|extent| [extent.range.start, extent.range.end - 1]).collect();
        indices.sort_unstable();
        indices.dedup();

        // Spans between consecutive indices. Which layers are present is constant within a span,
        // and also which of the layer boundaries coincide.
        let spans: Vec<(usize, usize)> = indices.windows(2).map(|w| (w[0], w[1])).collect();

        // For each span, the boundary that each layer boundary coincides with.
        // Two adjacent boundaries merge where the layer between them has zero height over the whole span, and the lowest index of such a group represents it.
        // The two layers that meet at a merged boundary then refer to the same curves and surfaces, which is what makes them share their interface exactly.
        let canonical: Vec<Vec<usize>> = spans.iter().map(|&(from, to)| {
            let mut result = vec![0; n_boundaries];
            for boundary in 1..n_boundaries {
                result[boundary] = if extents[boundary - 1].covers(from, to) {
                    boundary
                } else {
                    result[boundary - 1]
                };
            }

            result
        }).collect();

        Self {
            extents,
            spans,
            canonical,
            topology: Topology {
                vertices: Vec::new(),
                edges: Vec::new(),
                surfaces: Vec::new(),
                faces: Vec::new(),
                shells: Vec::new(),
            },
            vertex_index: HashMap::new(),
            edge_index: HashMap::new(),
            surface_index: HashMap::new(),
        }
    }

    // Adds the solid of the given layer.
    //
    // A boundary face has to end wherever the boundary it lies on changes, either because it
    // merges with another one or because a different layer lies on its other side. Both
    // layers that meet at a boundary see the same change and therefore split their faces in
    // the same places. A side face only has to end where one of the two boundaries that it
    // is ruled between changes.
    fn add_solid(&mut self, layer: usize) {
        let extents = self.extents;
        let belly = layer + 1;

        let covered: Vec<usize> = (0..self.spans.len()).filter(|&span| self.covers(layer, span)).collect();

        // The back boundary identifies the layer above it, so grouping by the boundary and
        // grouping by that layer amount to the same thing. The belly boundary is always the
        // layer's own, so there the layer below has to be asked for directly.
        let back_runs = group(&covered, |span| self.canonical[span][layer]);
        let belly_runs = group(&covered, |span| self.layer_below(layer, span));

        let mut faces = Vec::new();

        for &(first, last) in &back_runs {
            // The back boundary of a layer can be merged with that of a layer above which has
            // tapered out, whereas the belly boundary always belongs to the layer itself
            let back = self.canonical[first][layer];
            let (start, stop) = (self.spans[first].0, self.spans[last].1);

            // The back face, on the surface of the merged boundary so that the layer above
            // refers to the very same one. It faces the back, away from the positive side.
            let ends = (Some(self.width(start, back)), Some(self.width(stop, back)));
            let edges = self.rail_loop((first, last), ends, true, (back, LEFT), (back, RIGHT));
            faces.push(self.add_face(Surface::Boundary(back), false, edges));

            // The sides, ruled between the two boundaries of the layer. They change exactly
            // where the back boundary does, so they are split in the same places. Where the
            // layer tapers out, the two boundaries meet and there is no edge to close a side with.
            let ends = (self.height(start, layer, LEFT), self.height(stop, layer, LEFT));
            let edges = self.rail_loop((first, last), ends, true, (belly, LEFT), (back, LEFT));
            faces.push(self.add_face(Surface::Side { back, belly, side: LEFT }, true, edges));

            let ends = (self.height(start, layer, RIGHT), self.height(stop, layer, RIGHT));
            let edges = self.rail_loop((first, last), ends, false, (back, RIGHT), (belly, RIGHT));
            faces.push(self.add_face(Surface::Side { back, belly, side: RIGHT }, false, edges));
        }

        // The belly face is split where the layer below it changes instead. It faces the
        // belly, toward the positive side.
        for &(first, last) in &belly_runs {
            let (start, stop) = (self.spans[first].0, self.spans[last].1);

            let ends = (Some(self.width(start, belly)), Some(self.width(stop, belly)));
            let edges = self.rail_loop((first, last), ends, false, (belly, RIGHT), (belly, LEFT));
            faces.push(self.add_face(Surface::Boundary(belly), true, edges));
        }

        // Caps at the ends of the layer, unless it tapers in or out there
        let first = back_runs.first().expect("A layer covers at least one span").0;
        let last = back_runs.last().expect("A layer covers at least one span").1;

        if !extents[layer].tapered_start {
            faces.push(self.add_cap(self.spans[first].0, layer, self.canonical[first][layer], false));
        }
        if !extents[layer].tapered_end {
            faces.push(self.add_cap(self.spans[last].1, layer, self.canonical[last][layer], true));
        }

        self.topology.shells.push(faces);
    }

    // The loop around a face that is bounded by two rails running along the limb over a run
    // of spans, and closed at both ends by an edge across the cross section.
    //
    // The loop takes the end at the start of the run in the given orientation, runs along
    // the forward rail to the end of the run, takes the end there the other way round, and
    // returns along the backward rail. Where a layer tapers out its two boundaries meet,
    // leaving no edge to close the face with, so the ends are optional and the loop is one
    // edge shorter.
    fn rail_loop(
        &mut self,
        (first, last): (usize, usize),
        ends: (Option<usize>, Option<usize>),
        orientation: bool,
        forward: (usize, usize),
        backward: (usize, usize),
    ) -> Vec<OrientedEdge> {
        let mut edges = Vec::new();

        edges.extend(ends.0.map(|edge| OrientedEdge { edge, forward: orientation }));
        for span in first..=last {
            edges.push(OrientedEdge { edge: self.rail(forward.0, forward.1, span), forward: true });
        }

        edges.extend(ends.1.map(|edge| OrientedEdge { edge, forward: !orientation }));
        for span in (first..=last).rev() {
            edges.push(OrientedEdge { edge: self.rail(backward.0, backward.1, span), forward: false });
        }

        edges
    }

    // Adds the cross section face that closes a layer at the start or at the end of its range.
    //
    // The loop takes the height edge on the left side, the width edge of one boundary
    // against its direction, the height edge on the right side, and the width edge of the
    // other boundary along its direction. Which boundary comes first and which way the
    // height edges are run both swap between the two ends, which turns the loop around so
    // that each cap faces away from the layer. The plane of a cap faces the root, so only a
    // cap at the start of a layer points to its positive side.
    fn add_cap(&mut self, section: usize, layer: usize, back: usize, at_end: bool) -> usize {
        let belly = layer + 1;

        // A layer is capped only where it does not taper, so it has a height there
        let [left, right] = [LEFT, RIGHT].map(|side| {
            self.height(section, layer, side).expect("A layer has a positive height where it is capped")
        });

        let (near, far) = if at_end { (belly, back) } else { (back, belly) };

        let edges = vec![
            OrientedEdge { edge: left, forward: at_end },
            OrientedEdge { edge: self.width(section, near), forward: false },
            OrientedEdge { edge: right, forward: !at_end },
            OrientedEdge { edge: self.width(section, far), forward: true },
        ];

        self.add_face(Surface::Section(section), !at_end, edges)
    }

    fn add_face(&mut self, surface: Surface, positive: bool, edges: Vec<OrientedEdge>) -> usize {
        let surface = intern(&mut self.topology.surfaces, &mut self.surface_index, surface);
        self.topology.faces.push(Face { surface, positive, edges });

        self.topology.faces.len() - 1
    }

    // The vertex where the given boundary crosses the given side of the cross section. A
    // boundary that coincides there with the one before it, because the layer between them
    // has zero height, shares that one's vertex.
    fn vertex(&mut self, section: usize, boundary: usize, side: usize) -> usize {
        let mut boundary = boundary;
        while boundary > 0 && !self.extents[boundary - 1].positive_at(section) {
            boundary -= 1;
        }

        intern(&mut self.topology.vertices, &mut self.vertex_index, Vertex { section, boundary, side })
    }

    // The edge along the given boundary and side over the given span. It lies on whichever
    // boundary that one coincides with over the span, so that every layer touching there
    // gets the same edge.
    fn rail(&mut self, boundary: usize, side: usize, span: usize) -> usize {
        let boundary = self.canonical[span][boundary];
        let (from, to) = self.spans[span];

        let start = self.vertex(from, boundary, side);
        let end = self.vertex(to, boundary, side);

        intern(&mut self.topology.edges, &mut self.edge_index, Edge { start, end, kind: EdgeKind::Rail { boundary, side } })
    }

    // The edge across the cross section at the given boundary, from the right side to the left
    fn width(&mut self, section: usize, boundary: usize) -> usize {
        let start = self.vertex(section, boundary, RIGHT);
        let end = self.vertex(section, boundary, LEFT);

        intern(&mut self.topology.edges, &mut self.edge_index, Edge { start, end, kind: EdgeKind::Width })
    }

    // The edge through the given layer at the cross section, from its back to its belly, or
    // None where the layer has zero height and the two ends would be the same point
    fn height(&mut self, section: usize, layer: usize, side: usize) -> Option<usize> {
        if !self.extents[layer].positive_at(section) {
            return None;
        }

        let start = self.vertex(section, layer, side);
        let end = self.vertex(section, layer + 1, side);

        Some(intern(&mut self.topology.edges, &mut self.edge_index, Edge { start, end, kind: EdgeKind::Height }))
    }

    // Whether the given layer is present over the whole span
    fn covers(&self, layer: usize, span: usize) -> bool {
        let (from, to) = self.spans[span];
        self.extents[layer].covers(from, to)
    }

    // The layer directly below the given one over the span, passing over those that are
    // absent there, if there is one
    fn layer_below(&self, layer: usize, span: usize) -> Option<usize> {
        (layer + 1..self.extents.len()).find(|&other| self.covers(other, span))
    }
}

// Index of the given item in the list, adding it first if it is not there yet
fn intern<T: Copy + Eq + Hash>(items: &mut Vec<T>, index: &mut HashMap<T, usize>, item: T) -> usize {
    *index.entry(item).or_insert_with(|| {
        items.push(item);
        items.len() - 1
    })
}

// Splits the given consecutive spans into runs over which the key stays the same
fn group<K: PartialEq>(spans: &[usize], key: impl Fn(usize) -> K) -> Vec<(usize, usize)> {
    let mut result: Vec<(usize, usize)> = Vec::new();
    let mut previous: Option<K> = None;

    for &span in spans {
        let current = key(span);
        match (&previous, result.last_mut()) {
            (Some(previous), Some(last)) if *previous == current => last.1 = span,
            _ => result.push((span, span)),
        }

        previous = Some(current);
    }

    result
}
