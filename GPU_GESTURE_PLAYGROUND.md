# GPU gesture playground architecture

The coordinate-system prototype remains the owner of the camera, water solver,
mesh generation, and render pass. Gesture recognition is an independent data
path with one CPU boundary:

`OS touch events -> TouchQueue -> GPU storage buffers -> feature/state pass -> GestureSignal -> interaction/render`

`RawTouch`, `GestureState`, and `GestureSignal` are fixed-layout records. The
queue is preallocated and preserves began/ended/cancelled records when a frame
contains more samples than the render rate. `Tolerance` centralizes the
epsilon policy, including hysteresis for stable state transitions.

The current commit adds the reusable ABI and WGSL primitives plus CPU reference
tests. The older wgpu-0.6 renderer does not yet expose its `Device` and `Queue`
to a compute pipeline, so dispatch wiring and GPU timing are deliberately not
claimed here. The next incremental step is to add a compute pipeline to
`Renderer`, bind these four buffers, and feed its signals into `World`; this
can be done without changing the existing camera or water code.

There is no device benchmark yet. CPU reference tests cover queue ordering,
noisy circle features, signed angle, centroid, and curvature. Device testing,
GPU-vs-CPU recognition comparison, hit-test candidate buffers, and the optional
debug overlay remain explicit follow-up work.
