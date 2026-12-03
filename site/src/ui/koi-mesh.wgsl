// The koi's skin on WebGPU: the same mesh, palette and motion as the WebGL
// program in koi-skin.worker.ts. Image-space coordinates start at the upper
// left. BONES and the margin are checked against koi-rig.ts and
// koi-skin-protocol.ts by koi-mesh.test.ts.
const BONES = 25;
const MARGIN = vec2f(0.06, 1.7);

struct Rig {
  // vgpu's reflection wants a literal length here: BONES.
  vertebrae: array<vec4f, 25>,
  motion: array<vec4f, 5>,
  // aspect, 1 / aspect, tail direction
  proportions: vec3f,
  articulation: f32,
  tone: f32,
}
@group(0) @binding(0) var<uniform> rig: Rig;
@group(0) @binding(1) var ink: texture_2d<f32>;
@group(0) @binding(2) var inkSampler: sampler;

struct Skin {
  @builtin(position) position: vec4f,
  @location(0) inkUv: vec2f,
}

@vertex fn vs_main(
  @location(0) texcoord: vec2f,
  @location(1) anatomy: vec4f,
  @location(2) frontFins: vec4f,
  @location(3) rearFins: vec4f,
) -> Skin {
  var p = vec2f(texcoord.x, texcoord.y * rig.proportions.x);
  p += anatomy.xy * rig.motion[3].xy;
  p += vec2f(dot(frontFins, rig.motion[0]), dot(frontFins, rig.motion[1]));
  p += vec2f(dot(rearFins.xy, rig.motion[2].xy), dot(rearFins.xy, rig.motion[2].zw));

  let lobe = rearFins.z;
  let caudal = anatomy.z;
  let lobeDelta = rig.motion[3].w - rig.motion[3].z;
  p.x += caudal * rig.proportions.z * 0.009 * (lobe - 0.5) * lobeDelta;
  p.y += anatomy.w * rig.motion[4].x + caudal * 0.016 * (rig.motion[3].z + lobeDelta * lobe);

  let left = i32(min(floor(rearFins.w), f32(BONES - 2)));
  let bone = mix(rig.vertebrae[left], rig.vertebrae[left + 1], rearFins.w - f32(left));
  var posed = bone.xy + mat2x2f(bone.z, bone.w, -bone.w, bone.z) * p;
  posed.y *= rig.proportions.y;

  let padded = (mix(texcoord, posed, rig.articulation) + MARGIN) / (1.0 + 2.0 * MARGIN);
  var out: Skin;
  out.position = vec4f(padded * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
  out.inkUv = texcoord;
  return out;
}

// The ink is premultiplied: dimming scales the colour and keeps the alpha.
@fragment fn fs_main(@location(0) inkUv: vec2f) -> @location(0) vec4f {
  return textureSample(ink, inkSampler, inkUv) * vec4f(vec3f(rig.tone), 1.0);
}
