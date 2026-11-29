// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - post.js (iteration 94): the scene in HDR, a light bloom, a soft shoulder for what is brighter than white.
// The world is drawn into a half-float target (with MSAA), so fire, blasts and muzzle flashes can be brighter than 1;
// only that excess blooms: it is cut off at fx_bloom_threshold, halved down a pyramid of mips and spread back up
// (dual-filter blur: five taps down, eight up, cheap at any size), then added over the scene. Below white the palette is
// left as it was; above it a soft shoulder keeps the cores of the flames white-hot instead of clipping.
'use strict';

const POST = { ready: false, w: 0, h: 0 };
const POST_VS = `varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`;
function postMat(fs, uniforms, blend) {
  return new THREE.ShaderMaterial({ vertexShader: POST_VS, fragmentShader: fs, uniforms, depthTest: false, depthWrite: false,
    blending: blend ? THREE.AdditiveBlending : THREE.NoBlending, transparent: !!blend });
}
function postInit() {
  POST.cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  POST.quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2)); POST.quad.frustumCulled = false;
  POST.scene = new THREE.Scene(); POST.scene.add(POST.quad);
  POST.pre = postMat(`uniform sampler2D src; uniform float thr; uniform vec2 px; varying vec2 vUv;
    void main() { vec3 c = vec3(0.0);
      for (int i = 0; i < 4; i++) { vec2 o = vec2(i == 0 || i == 2 ? -1.0 : 1.0, i < 2 ? -1.0 : 1.0) * px;
        vec3 s = texture2D(src, vUv + o).rgb; float b = max(s.r, max(s.g, s.b)), e = max(b - thr, 0.0);
        c += s * (e / max(b, 1e-4)) / (1.0 + e * 0.25); } // the excess over the threshold, tamed so one pixel cannot flood the screen
      gl_FragColor = vec4(c * 0.25, 1.0); }`, { src: { value: null }, thr: { value: 1 }, px: { value: new THREE.Vector2() } });
  POST.down = postMat(`uniform sampler2D src; uniform vec2 px; varying vec2 vUv;
    void main() { vec3 c = texture2D(src, vUv).rgb * 4.0 + texture2D(src, vUv + px * vec2(-1, -1)).rgb + texture2D(src, vUv + px * vec2(1, -1)).rgb
      + texture2D(src, vUv + px * vec2(-1, 1)).rgb + texture2D(src, vUv + px * vec2(1, 1)).rgb; gl_FragColor = vec4(c / 8.0, 1.0); }`,
    { src: { value: null }, px: { value: new THREE.Vector2() } });
  POST.up = postMat(`uniform sampler2D src; uniform vec2 px; varying vec2 vUv;
    void main() { vec3 c = texture2D(src, vUv + px * vec2(-2, 0)).rgb + texture2D(src, vUv + px * vec2(2, 0)).rgb
      + texture2D(src, vUv + px * vec2(0, -2)).rgb + texture2D(src, vUv + px * vec2(0, 2)).rgb
      + (texture2D(src, vUv + px * vec2(-1, -1)).rgb + texture2D(src, vUv + px * vec2(1, -1)).rgb
      + texture2D(src, vUv + px * vec2(-1, 1)).rgb + texture2D(src, vUv + px * vec2(1, 1)).rgb) * 2.0; gl_FragColor = vec4(c / 12.0, 1.0); }`,
    { src: { value: null }, px: { value: new THREE.Vector2() } }, true);
  POST.comp = postMat(`uniform sampler2D scene, bloom; uniform float k; varying vec2 vUv;
    void main() { vec3 c = texture2D(scene, vUv).rgb + texture2D(bloom, vUv).rgb * k;
      float m = max(c.r, max(c.g, c.b));
      if (m > 0.9) { float s = 0.9 + (1.0 - exp(-(m - 0.9) * 2.5)) * 0.1; c *= s / m; c = mix(c, vec3(s), smoothstep(1.3, 5.0, m) * 0.55); } // brighter than white goes white-hot, not clipped
      gl_FragColor = linearToOutputTexel(vec4(c, 1.0)); }`, { scene: { value: null }, bloom: { value: null }, k: { value: 1 } });
  POST.ready = true;
}
function postSize() {
  const v = R3.renderer.getDrawingBufferSize(new THREE.Vector2()), w = v.x, h = v.y;
  if (w === POST.w && h === POST.h) return;
  for (const t of [POST.rt, ...(POST.mips || [])]) if (t) t.dispose();
  POST.w = w; POST.h = h;
  POST.rt = new THREE.WebGLRenderTarget(w, h, { type: THREE.HalfFloatType, samples: CHEAP ? 0 : 4, depthBuffer: true });
  POST.mips = [];
  let mw = w >> 1, mh = h >> 1;
  for (let i = 0; i < 5 && mw > 4 && mh > 4; i++) { POST.mips.push(new THREE.WebGLRenderTarget(mw, mh, { type: THREE.HalfFloatType, depthBuffer: false })); mw >>= 1; mh >>= 1; }
}
function postPass(mat, target) { POST.quad.material = mat; R3.renderer.setRenderTarget(target); R3.renderer.render(POST.scene, POST.cam); }
/** Draws scene through camera with the bloom (fx_bloom 0: straight to the screen, as before). */
function postRender(scene, camera) {
  const r = R3.renderer;
  if (!tune.fx_bloom || !r.capabilities.isWebGL2) { r.setRenderTarget(null); r.render(scene, camera); return; }
  if (!POST.ready) postInit();
  postSize();
  r.setRenderTarget(POST.rt); r.render(scene, camera);
  const M = POST.mips;
  POST.pre.uniforms.src.value = POST.rt.texture; POST.pre.uniforms.thr.value = tune.fx_bloom_threshold; POST.pre.uniforms.px.value.set(0.5 / POST.w, 0.5 / POST.h); postPass(POST.pre, M[0]);
  for (let i = 1; i < M.length; i++) { POST.down.uniforms.src.value = M[i - 1].texture; POST.down.uniforms.px.value.set(1 / M[i - 1].width, 1 / M[i - 1].height); postPass(POST.down, M[i]); }
  r.autoClear = false;
  for (let i = M.length - 1; i > 0; i--) { POST.up.uniforms.src.value = M[i].texture; POST.up.uniforms.px.value.set(0.5 / M[i].width, 0.5 / M[i].height); postPass(POST.up, M[i - 1]); }
  r.autoClear = true;
  POST.comp.uniforms.scene.value = POST.rt.texture; POST.comp.uniforms.bloom.value = M[0].texture; POST.comp.uniforms.k.value = tune.fx_bloom;
  postPass(POST.comp, null);
}
