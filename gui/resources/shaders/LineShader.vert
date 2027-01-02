#version 120

attribute vec3 modelPosition;
attribute vec3 modelColor;
attribute float modelDistance;

varying vec3 fragColor;
varying float fragDistance;

uniform mat4 transformation;
uniform float pixelSize;    // Size of a pixel in the units of the model

void main()
{
    gl_Position = transformation*vec4(modelPosition, 1.0);
    fragColor = modelColor;
    fragDistance = modelDistance/pixelSize;
}
