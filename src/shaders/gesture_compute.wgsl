// GPU gesture feature extraction and state-machine primitives.
// Bindings are intentionally generic so several recognizers can be evaluated
// in one dispatch. Application actions consume GestureSignal, never this file.
struct RawTouch { id: u32, phase: u32, position: vec2<f32>, timestamp: f32, radius: f32, pressure: f32, padding: f32 };
struct GestureState {
    lifecycle: u32, gestureType: u32, fingerCount: u32, sequence: u32,
    startedAt: f32, lastTimestamp: f32, pathLength: f32, accumulatedAngle: f32,
    startCentroid: vec2<f32>, centroid: vec2<f32>, startRadius: f32, radius: f32,
    maximumDisplacement: f32, radialError: f32, targetEntity: u32, padding: vec3<u32>,
};
struct GestureSignal {
    instanceId: u32, gestureType: u32, targetEntity: u32, lifecycle: u32,
    timestamp: f32, padding: vec3<f32>, parameters: array<f32, 8>,
};

@group(0) @binding(0) var<storage, read> touches: array<RawTouch>;
@group(0) @binding(1) var<storage, read_write> states: array<GestureState>;
@group(0) @binding(2) var<storage, read_write> signals: array<GestureSignal>;
@group(0) @binding(3) var<uniform> counts: vec4<u32>; // touch count, recognizer count, signal capacity, frame index

fn safeDirection(v: vec2<f32>) -> vec2<f32> {
    let lengthSquared = dot(v, v);
    return select(vec2<f32>(0.0), v * inverseSqrt(lengthSquared), lengthSquared > 0.000001);
}
fn displacement(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return b - a; }
fn speed(a: vec2<f32>, b: vec2<f32>, dt: f32) -> vec2<f32> { return displacement(a, b) / max(dt, 0.000001); }
fn acceleration(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, dt: f32) -> vec2<f32> {
    return (speed(b, c, dt) - speed(a, b, dt)) / max(dt, 0.000001);
}
fn signedAngle(a: vec2<f32>, b: vec2<f32>) -> f32 { return atan2(a.x * b.y - a.y * b.x, dot(a, b)); }
fn centroid(first: u32, count: u32) -> vec2<f32> {
    var result = vec2<f32>(0.0);
    for (var i = first; i < min(first + count, counts.x); i++) { result += touches[i].position; }
    return result / max(f32(count), 1.0);
}
fn pairDistance(a: vec2<f32>, b: vec2<f32>) -> f32 { return distance(a, b); }
fn radialError(point: vec2<f32>, center: vec2<f32>, radius: f32) -> f32 { return abs(distance(point, center) - radius); }
fn direction(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return safeDirection(displacement(a, b)); }
fn contactDuration(start: f32, end: f32) -> f32 { return max(end - start, 0.0); }
fn pathLength(first: u32, count: u32) -> f32 {
    var result = 0.0;
    if (count < 2u) { return result; }
    for (var i = first + 1u; i < min(first + count, counts.x); i++) {
        result += distance(touches[i - 1u].position, touches[i].position);
    }
    return result;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= counts.y) { return; }
    // The full recognizer definitions are data-driven. This pass updates
    // persistent feature state; a later compatible stage emits signals.
    var state = states[id.x];
    if (state.lifecycle == 6u) { return; }
    let sampleCount = min(counts.x, 64u);
    if (sampleCount > 1u) {
        let previous = touches[sampleCount - 2u].position;
        let current = touches[sampleCount - 1u].position;
        state.pathLength += distance(previous, current);
        state.centroid = centroid(0u, sampleCount);
        state.maximumDisplacement = max(state.maximumDisplacement, distance(state.startCentroid, state.centroid));
    }
    states[id.x] = state;
}
