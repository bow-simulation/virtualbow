#version 120

varying vec3 fragColor;
varying float fragDistance;    // Distance from the start of the line in pixels

// Dash-dot pattern, lengths in pixels
const float DASH = 16.0;
const float GAP = 5.0;
const float DOT = 3.0;

void main()
{
    float d = mod(fragDistance, DASH + GAP + DOT + GAP);
    bool dash = d < DASH;
    bool dot = d > DASH + GAP && d < DASH + GAP + DOT;

    if(!dash && !dot) {
        discard;
    }

    gl_FragColor = vec4(fragColor, 1.0);
}
