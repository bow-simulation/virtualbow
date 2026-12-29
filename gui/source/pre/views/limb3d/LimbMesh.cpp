#include "LimbMesh.hpp"
#include "solver/BowResult.hpp"
#include "Colors.hpp"
#include <QVector3D>
#include <QColor>
#include <algorithm>
#include <array>

LimbMesh::LimbMesh(const LimbInfo& geometry, const std::vector<QColor>& layerColors, const QList<int>& selectedLayers, const QList<int>& selectedProfileSegments)
    : faces_right(GL_QUADS),
      faces_left(GL_QUADS)
{
    size_t nLayers = geometry.heights[0].size();
    size_t nSegments = geometry.heights.size() - 1;

    // Colors of the layers outside and inside of the selected profile segments
    std::vector<QColor> regularColors(nLayers);
    for(size_t i = 0; i < nLayers; ++i) {
        regularColors[i] = selectedLayers.contains(i) ? SELECTION_COLOR : layerColors[i];
    }
    const std::vector<QColor> selectedColors(nLayers, SELECTION_COLOR);

    // Transition points between layers at the left and right of the previous and next cross section
    std::vector<QVector3D> points_l_prev(nLayers + 1);
    std::vector<QVector3D> points_l_next(nLayers + 1);
    std::vector<QVector3D> points_r_prev(nLayers + 1);
    std::vector<QVector3D> points_r_next(nLayers + 1);

    // Iterate over segments, i.e. pairs of a previous and a next cross section
    for(size_t iSegment = 0; iSegment < nSegments; ++iSegment) {
        std::array<double, 3> profile_prev = geometry.position_eval[iSegment];
        std::array<double, 3> profile_next = geometry.position_eval[iSegment + 1];

        QVector3D center_prev  ( profile_prev[0], profile_prev[1], 0.0 );
        QVector3D normal_w_prev( 0.0, 0.0, 1.0 );
        QVector3D normal_h_prev(-sin(profile_prev[2]), cos(profile_prev[2]), 0.0 );

        QVector3D center_next  ( profile_next[0], profile_next[1], 0.0 );
        QVector3D normal_w_next( 0.0, 0.0, 1.0 );
        QVector3D normal_h_next(-sin(profile_next[2]), cos(profile_next[2]), 0.0 );

        double w_prev = geometry.width[iSegment];
        double w_next = geometry.width[iSegment + 1];

        auto y_prev = geometry.bounds[iSegment];
        auto y_next = geometry.bounds[iSegment + 1];

        for(size_t j = 0; j < nLayers + 1; ++j) {
            points_r_prev[j] = center_prev + 0.5*w_prev*normal_w_prev + y_prev[j]*normal_h_prev;
            points_r_next[j] = center_next + 0.5*w_next*normal_w_next + y_next[j]*normal_h_next;
            points_l_prev[j] = center_prev - 0.5*w_prev*normal_w_prev + y_prev[j]*normal_h_prev;
            points_l_next[j] = center_next - 0.5*w_next*normal_w_next + y_next[j]*normal_h_next;
        }

        // Decided by the middle between the two cross sections, which are close enough to each other for the exact boundary not to matter
        double middle = 0.5*(geometry.length[iSegment] + geometry.length[iSegment + 1]);
        bool selected = std::ranges::any_of(selectedProfileSegments, [&](int i) {
            return middle > geometry.segment_bounds[i] && middle < geometry.segment_bounds[i + 1];
        });
        const std::vector<QColor>& colors = selected ? selectedColors : regularColors;

        // Sides
        for(size_t iLayer = 0; iLayer < nLayers; ++iLayer) {
            // Only layers with height != 0
            if(y_prev[iLayer] != y_prev[iLayer+1] || y_next[iLayer] != y_next[iLayer+1]) {
                // Left
                addQuad(points_l_prev[iLayer], points_l_next[iLayer], points_l_next[iLayer+1], points_l_prev[iLayer+1], colors[iLayer]);

                // Right
                addQuad(points_r_prev[iLayer], points_r_prev[iLayer+1], points_r_next[iLayer+1], points_r_next[iLayer], colors[iLayer]);

                // Start
                if(iSegment == 0) {
                    addQuad(points_r_prev[iLayer], points_l_prev[iLayer], points_l_prev[iLayer+1], points_r_prev[iLayer+1], colors[iLayer]);
                }
                // End
                if(iSegment == nSegments - 1) {
                    addQuad(points_r_next[iLayer], points_r_next[iLayer+1], points_l_next[iLayer+1], points_l_next[iLayer], colors[iLayer]);
                }
            }
        }

        // Back
        for(size_t iLayer = 0; iLayer < nLayers; ++iLayer) {
            // Find first layer with height != 0
            if(y_prev[iLayer] != y_prev[iLayer+1] || y_next[iLayer] != y_next[iLayer+1]) {
                addQuad(points_l_prev[iLayer], points_r_prev[iLayer], points_r_next[iLayer], points_l_next[iLayer], colors[iLayer]);
                break;
            }
        }

        // Belly
        for(size_t iLayer = nLayers; iLayer > 0; --iLayer) {
            // Find first layer with height != 0
            if(y_prev[iLayer] != y_prev[iLayer-1] || y_next[iLayer] != y_next[iLayer-1]) {
                addQuad(points_l_prev[iLayer], points_l_next[iLayer], points_r_next[iLayer], points_r_prev[iLayer], colors[iLayer-1]);
                break;
            }
        }

        /*
        // Sides
        for(size_t jLayer = 0; jLayer < nLayers; ++jLayer) {
            // Only layers with height != 0
            if(y_prev[jLayer] != y_prev[jLayer + 1] || y_next[jLayer] != y_next[jLayer + 1]) {
                // Left
                addQuad(points_r_prev[jLayer], points_r_next[jLayer], points_r_next[jLayer + 1], points_r_prev[jLayer + 1], colors[jLayer]);

                // Right
                addQuad(points_l_next[jLayer], points_l_prev[jLayer], points_l_prev[jLayer + 1], points_l_next[jLayer + 1], colors[jLayer]);

                // Start
                if(iSegment == 0) {
                    addQuad(points_l_prev[jLayer], points_r_prev[jLayer], points_r_prev[jLayer + 1], points_l_prev[jLayer + 1], colors[jLayer]);
                }

                // End
                if(iSegment == nSegments - 1) {
                    addQuad(points_r_next[jLayer], points_l_next[jLayer], points_l_next[jLayer + 1], points_r_next[jLayer + 1], colors[jLayer]);
                }
            }
        }

        // Back

        for(size_t jLayer = nLayers - 1; jLayer >= 0; --jLayer) {
            // Iterate from the top down and only draw the back of the first layer with height != 0
            if(y_prev[jLayer] != y_prev[jLayer + 1] || y_next[jLayer] != y_next[jLayer + 1]) {
                addQuad(points_l_prev[jLayer + 1], points_r_prev[jLayer + 1], points_r_next[jLayer + 1], points_l_next[jLayer + 1], colors[jLayer]);
                break;
            }
        }

        for(size_t iLayer = 0; iLayer < nLayers; ++iLayer) {
            // Iterate from the bottom up and only draw the belly of the first layer with height != 0
            if(y_prev[iLayer] != y_prev[iLayer + 1] || y_next[iLayer] != y_next[iLayer + 1]) {
                addQuad(points_l_prev[iLayer], points_l_next[iLayer], points_r_next[iLayer], points_r_prev[iLayer], colors[iLayer]);
                break;
            }
        }
        */
    }
}


void LimbMesh::addQuad(const QVector3D& p0, const QVector3D& p1, const QVector3D& p2, const QVector3D& p3, const QColor& color) {
    QVector3D q0{-p0.x(), p0.y(), p0.z()};
    QVector3D q1{-p3.x(), p3.y(), p3.z()};
    QVector3D q2{-p2.x(), p2.y(), p2.z()};
    QVector3D q3{-p1.x(), p1.y(), p1.z()};

    faces_right.addQuad(p0, p1, p2, p3, color);
    faces_left.addQuad(q0, q1, q2, q3, color);
}
