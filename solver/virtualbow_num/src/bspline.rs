use std::fmt::{Display, Formatter};
use nalgebra::{DMatrix, SVector};

// Errors that can occur while constructing an interpolating B-Spline
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplineError {
    TooFewPoints { points: usize, min: usize },   // Not enough data points for the requested degree
    LengthMismatch { args: usize, vals: usize },  // Numbers of arguments and values don't match
    ArgumentsNotIncreasing(usize),                // Arguments are not strictly increasing, index of the offending argument
    SingularSystem,                               // The interpolation system could not be solved
}

impl Display for SplineError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFewPoints { points, min } => write!(f, "At least {min} data points are required, got {points}"),
            Self::LengthMismatch { args, vals } => write!(f, "Number of arguments ({args}) and values ({vals}) must be equal"),
            Self::ArgumentsNotIncreasing(i) => write!(f, "Arguments must be strictly increasing, violated at index {i}"),
            Self::SingularSystem => write!(f, "The interpolation system is singular"),
        }
    }
}

impl std::error::Error for SplineError {}

// A B-Spline curve of arbitrary degree with values in D dimensions.
//
// The knots include the repeated boundary knots, i.e. the knot vector has
// coefficients.len() + degree + 1 entries. This matches the (t, c, k) representation
// used by scipy. The equivalent form with distinct knot values and explicit
// multiplicities is produced by compress_knots.
#[derive(Debug, Clone, PartialEq)]
pub struct BSpline<const D: usize> {
    degree: usize,
    knots: Vec<f64>,
    coefficients: Vec<SVector<f64, D>>,
}

impl<const D: usize> BSpline<D> {
    pub fn degree(&self) -> usize {
        self.degree
    }

    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    pub fn coefficients(&self) -> &[SVector<f64, D>] {
        &self.coefficients
    }

    pub fn arg_min(&self) -> f64 {
        self.knots[self.degree]
    }

    pub fn arg_max(&self) -> f64 {
        self.knots[self.coefficients.len()]
    }

    // Evaluates the curve at the given argument by means of de Boor's algorithm.
    // Arguments outside of [arg_min, arg_max] are clamped to that interval.
    pub fn value(&self, arg: f64) -> SVector<f64, D> {
        let p = self.degree;
        let arg = arg.clamp(self.arg_min(), self.arg_max());
        let span = find_span(&self.knots, p, self.coefficients.len(), arg);

        // Local copy of the p + 1 coefficients that influence this span
        let mut d: Vec<SVector<f64, D>> = (0..=p).map(|j| self.coefficients[span - p + j]).collect();

        for r in 1..=p {
            for j in (r..=p).rev() {
                let i = span - p + j;
                let a = (arg - self.knots[i])/(self.knots[i + p + 1 - r] - self.knots[i]);
                d[j] = d[j - 1]*(1.0 - a) + d[j]*a;
            }
        }

        d[p]
    }
}

// Splits a knot vector with repeated values into distinct knots and their
// multiplicities, the equivalent form in which knot vectors are commonly stated.
// It is the form that the STEP format expects, for example.
pub fn compress_knots(knots: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut values: Vec<f64> = Vec::new();
    let mut multiplicities: Vec<usize> = Vec::new();

    for &knot in knots {
        if values.last() == Some(&knot) {
            *multiplicities.last_mut().expect("Values and multiplicities have equal length") += 1;
        }
        else {
            values.push(knot);
            multiplicities.push(1);
        }
    }

    (values, multiplicities)
}

// Interpolates the given points with a B-Spline curve of the given degree, using
// not-a-knot boundary conditions.
//
// This is a port of scipy's make_interp_spline(x, y, k) with default arguments and
// produces the same knots and coefficients up to numerical accuracy.
pub fn make_interp_spline<const D: usize>(args: &[f64], vals: &[SVector<f64, D>], degree: usize) -> Result<BSpline<D>, SplineError> {
    if args.len() != vals.len() {
        return Err(SplineError::LengthMismatch { args: args.len(), vals: vals.len() });
    }
    if args.len() < degree + 1 {
        return Err(SplineError::TooFewPoints { points: args.len(), min: degree + 1 });
    }
    if let Some(i) = args.windows(2).position(|w| w[0] >= w[1]) {
        return Err(SplineError::ArgumentsNotIncreasing(i + 1));
    }

    let n = args.len();
    let knots = not_a_knot(args, degree);

    // Collocation matrix of the B-Spline basis evaluated at the arguments. Row i holds
    // the degree + 1 nonzero basis functions at args[i], which makes the matrix banded.
    // It is solved as a dense system here, which is uncritical for the number of
    // sections that are realistic for a limb export.
    let mut matrix = DMatrix::zeros(n, n);
    let mut basis = vec![0.0; degree + 1];
    let mut scratch = BasisScratch::new(degree);

    for (i, &arg) in args.iter().enumerate() {
        let span = find_span(&knots, degree, n, arg);
        basis_functions(&knots, degree, span, arg, &mut basis, &mut scratch);

        for (r, &value) in basis.iter().enumerate() {
            matrix[(i, span - degree + r)] = value;
        }
    }

    // Right hand side, one column per dimension
    let mut rhs = DMatrix::zeros(n, D);
    for (i, val) in vals.iter().enumerate() {
        for j in 0..D {
            rhs[(i, j)] = val[j];
        }
    }

    let solution = matrix.lu().solve(&rhs).ok_or(SplineError::SingularSystem)?;
    let coefficients = (0..n).map(|i| SVector::<f64, D>::from_fn(|j, _| solution[(i, j)])).collect();

    Ok(BSpline { degree, knots, coefficients })
}

// Constructs the knot vector for not-a-knot boundary conditions by omitting the
// ceil(degree/2) interior knot candidates closest to each end and clamping the
// boundaries. For odd degrees the candidates are the arguments themselves, for even
// degrees they are the midpoints between them.
// cf. de Boor, XIII(12)
fn not_a_knot(args: &[f64], degree: usize) -> Vec<f64> {
    // Degree zero has no boundary conditions to speak of and is special-cased by scipy
    // as well. The result is a piecewise constant curve through the given values.
    if degree == 0 {
        let mut knots = args.to_vec();
        knots.push(args[args.len() - 1]);

        return knots;
    }

    let k2 = degree.div_ceil(2);

    let interior: Vec<f64> = if degree.is_multiple_of(2) {
        args.windows(2).map(|w| 0.5*(w[0] + w[1])).collect()
    } else {
        args.to_vec()
    };

    let mut knots = Vec::with_capacity(args.len() + degree + 1);
    knots.extend(std::iter::repeat_n(args[0], degree + 1));
    knots.extend_from_slice(&interior[k2..interior.len() - k2]);
    knots.extend(std::iter::repeat_n(args[args.len() - 1], degree + 1));

    knots
}

// Finds the index of the knot span containing the given argument, such that
// knots[span] <= arg < knots[span + 1]. The last span is used for arguments at or
// beyond the upper end, so that the curve includes its end point.
// n is the number of coefficients, i.e. the number of basis functions.
fn find_span(knots: &[f64], degree: usize, n: usize, arg: f64) -> usize {
    if arg >= knots[n] {
        return n - 1;
    }
    if arg <= knots[degree] {
        return degree;
    }

    let mut lower = degree;
    let mut upper = n;
    let mut center = (lower + upper)/2;

    while arg < knots[center] || arg >= knots[center + 1] {
        if arg < knots[center] {
            upper = center;
        } else {
            lower = center;
        }
        center = (lower + upper)/2;
    }

    center
}

// Reusable buffers for basis_functions, to keep it free of allocations
struct BasisScratch {
    left: Vec<f64>,
    right: Vec<f64>,
}

impl BasisScratch {
    fn new(degree: usize) -> Self {
        Self { left: vec![0.0; degree + 1], right: vec![0.0; degree + 1] }
    }
}

// Evaluates the degree + 1 basis functions that are nonzero on the given knot span.
// On return, basis[r] is the value of the basis function with index span - degree + r.
fn basis_functions(knots: &[f64], degree: usize, span: usize, arg: f64, basis: &mut [f64], scratch: &mut BasisScratch) {
    let left = &mut scratch.left;
    let right = &mut scratch.right;

    basis[0] = 1.0;
    for j in 1..=degree {
        left[j] = arg - knots[span + 1 - j];
        right[j] = knots[span + j] - arg;

        let mut saved = 0.0;
        for r in 0..j {
            let temp = basis[r]/(right[r + 1] + left[j - r]);
            basis[r] = saved + right[r + 1]*temp;
            saved = left[j - r]*temp;
        }
        basis[j] = saved;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::vector;

    fn points(n: usize) -> Vec<SVector<f64, 2>> {
        (0..n).map(|i| vector![i as f64, (i*i) as f64]).collect()
    }

    fn args(n: usize) -> Vec<f64> {
        (0..n).map(|i| i as f64).collect()
    }

    #[test]
    fn test_invalid_arguments() {
        assert_eq!(make_interp_spline(&args(8), &points(7), 3), Err(SplineError::LengthMismatch { args: 8, vals: 7 }));
        assert_eq!(make_interp_spline(&args(3), &points(3), 3), Err(SplineError::TooFewPoints { points: 3, min: 4 }));
        assert_eq!(make_interp_spline(&args(4), &points(4), 5), Err(SplineError::TooFewPoints { points: 4, min: 6 }));

        // Repeated and decreasing arguments
        assert_eq!(make_interp_spline(&[0.0, 1.0, 1.0, 2.0, 3.0], &points(5), 3), Err(SplineError::ArgumentsNotIncreasing(2)));
        assert_eq!(make_interp_spline(&[0.0, 1.0, 3.0, 2.0, 4.0], &points(5), 3), Err(SplineError::ArgumentsNotIncreasing(3)));
    }

    #[test]
    fn test_knot_vector() {
        // Boundary knots are repeated degree + 1 times. The interior knots are the
        // arguments (odd degree) or the midpoints between them (even degree), with the
        // ceil(degree/2) outermost ones on each side omitted.
        let expected: [(usize, &[f64]); 6] = [
            (0, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 7.0]),
            (1, &[0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 7.0]),
            (2, &[0.0, 0.0, 0.0, 1.5, 2.5, 3.5, 4.5, 5.5, 7.0, 7.0, 7.0]),
            (3, &[0.0, 0.0, 0.0, 0.0, 2.0, 3.0, 4.0, 5.0, 7.0, 7.0, 7.0, 7.0]),
            (4, &[0.0, 0.0, 0.0, 0.0, 0.0, 2.5, 3.5, 4.5, 7.0, 7.0, 7.0, 7.0, 7.0]),
            (5, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 4.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0]),
        ];

        for (degree, knots) in expected {
            let spline = make_interp_spline(&args(8), &points(8), degree).unwrap();
            assert_eq!(spline.knots(), knots, "degree {degree}");
            assert_eq!(spline.coefficients().len(), 8, "degree {degree}");
            assert_eq!(spline.knots().len(), spline.coefficients().len() + degree + 1, "degree {degree}");
        }
    }

    #[test]
    fn test_argument_range() {
        let spline = make_interp_spline(&[0.5, 1.5, 2.5, 4.5, 8.5], &points(5), 3).unwrap();
        assert_eq!(spline.arg_min(), 0.5);
        assert_eq!(spline.arg_max(), 8.5);
    }

    #[test]
    fn test_polynomial_is_reproduced_exactly() {
        // A cubic spline through samples of a cubic polynomial must reproduce it, which
        // is a property of the not-a-knot boundary conditions specifically
        let x = args(8);
        let vals: Vec<SVector<f64, 2>> = x.iter().map(|&x| vector![x*x*x - 2.0*x, 3.0*x*x + 1.0]).collect();
        let spline = make_interp_spline(&x, &vals, 3).unwrap();

        for i in 0..=70 {
            let x = 0.1*(i as f64);
            let value = spline.value(x);
            assert!((value[0] - (x*x*x - 2.0*x)).abs() < 1e-12, "at x = {x}");
            assert!((value[1] - (3.0*x*x + 1.0)).abs() < 1e-12, "at x = {x}");
        }
    }

    #[test]
    fn test_evaluation_outside_of_range_is_clamped() {
        let spline = make_interp_spline(&args(8), &points(8), 3).unwrap();
        assert_eq!(spline.value(-10.0), spline.value(spline.arg_min()));
        assert_eq!(spline.value(20.0), spline.value(spline.arg_max()));
    }

    #[test]
    fn test_compress_knots() {
        // The knot vector of a cubic interpolating spline, as produced by make_interp_spline
        let knots = [0.0, 0.0, 0.0, 0.0, 2.0, 3.0, 4.0, 5.0, 7.0, 7.0, 7.0, 7.0];
        let (values, multiplicities) = compress_knots(&knots);

        assert_eq!(values, [0.0, 2.0, 3.0, 4.0, 5.0, 7.0]);
        assert_eq!(multiplicities, [4, 1, 1, 1, 1, 4]);
        assert_eq!(multiplicities.iter().sum::<usize>(), knots.len());

        // Ends with an odd multiplicity in the middle of the vector
        let (values, multiplicities) = compress_knots(&[0.0, 1.0, 1.0, 1.0, 2.0]);
        assert_eq!(values, [0.0, 1.0, 2.0]);
        assert_eq!(multiplicities, [1, 3, 1]);

        // The sum of the multiplicities is the original number of knots, and the resulting
        // values are strictly increasing as the format requires
        assert_eq!(compress_knots(&[]), (vec![], vec![]));
        assert!(values.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(multiplicities.iter().sum::<usize>(), 5);
    }
}
