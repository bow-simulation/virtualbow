# Generates reference data for the interpolating B-Spline implementation by
# evaluating scipy's make_interp_spline, which is the function that the Python
# prototype of the STEP export used.
#
# Usage (requires numpy and scipy):
#
#     python generate_spline_reference.py
#
# The result is written to spline_reference.json next to this script and is
# consumed by tests/interp_spline.rs. Regenerate it only when a test case is
# added or changed, since the point of the file is to pin down the expected
# output independently of the Rust implementation.

import json
from pathlib import Path

import numpy as np
from scipy.interpolate import make_interp_spline


def case(name, degree, args, vals, n_eval=37):
    args = np.asarray(args, dtype=float)
    vals = np.asarray(vals, dtype=float)

    spline = make_interp_spline(args, vals, degree)
    eval_args = np.linspace(args[0], args[-1], n_eval)

    return {
        "name": name,
        "degree": degree,
        "args": args.tolist(),
        "vals": vals.tolist(),
        "knots": spline.t.tolist(),
        "coefficients": np.asarray(spline.c, dtype=float).tolist(),
        "eval_args": eval_args.tolist(),
        "eval_vals": np.asarray(spline(eval_args), dtype=float).tolist(),
    }


def main():
    cases = []

    # Minimal number of points for a cubic spline
    x = np.arange(4.0)
    cases.append(case("cubic_minimal", 3, x, np.column_stack([x, x**2, x**3])))

    # Uniform integer arguments
    x = np.arange(8.0)
    cases.append(case("cubic_polynomial", 3, x, np.column_stack([x, x**2, x**3])))

    # Non-uniform arguments and non-monotonic values
    x = np.array([0.0, 0.3, 0.4, 1.7, 2.9, 3.0, 5.5, 6.0, 9.1])
    cases.append(case("cubic_nonuniform", 3, x, np.column_stack([np.sin(x), np.cos(2.0*x), np.exp(-x)])))

    # Values that differ by several orders of magnitude between the dimensions
    x = np.linspace(-2.0, 2.0, 11)
    cases.append(case("cubic_mixed_scales", 3, x, np.column_stack([1e-6*x, x, 1e6*x**2])))

    # Degrees other than three. Even degrees place the interior knots at the midpoints
    # between the arguments rather than at the arguments themselves.
    x = np.arange(8.0)
    for degree, name in [(0, "constant"), (1, "linear"), (2, "quadratic"), (4, "quartic"), (5, "quintic")]:
        cases.append(case(f"{name}_polynomial", degree, x, np.column_stack([x, x**2, x**3])))

    # Even degree with non-uniform arguments, where the midpoints are not equidistant
    x = np.array([0.0, 0.3, 0.4, 1.7, 2.9, 3.0, 5.5, 6.0, 9.1])
    cases.append(case("quadratic_nonuniform", 2, x, np.column_stack([np.sin(x), np.cos(2.0*x), np.exp(-x)])))

    # A larger system, to exercise the solver at a more realistic size
    x = np.linspace(0.0, 4.0*np.pi, 100)
    cases.append(case("cubic_long", 3, x, np.column_stack([np.sin(x), np.cos(x), x/(1.0 + x**2)]), n_eval=101))

    path = Path(__file__).with_name("spline_reference.json")
    path.write_text(json.dumps(cases, indent=1), encoding="utf-8")
    print(f"Wrote {len(cases)} cases to {path}")


if __name__ == "__main__":
    main()
