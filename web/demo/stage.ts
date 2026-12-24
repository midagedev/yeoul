// The scenes behind the first screen. three.js renders them small, two by four pixels for each character.

import { Mesh, OrthographicCamera, PlaneGeometry, Scene, ShaderMaterial, Vector2, Vector4, WebGLRenderer, WebGLRenderTarget, type Camera } from 'three'
import { island } from './island'

/** `turn` and `tilt` are what a drag changes. A scene decides what they mean. */
export type World = { scene: Scene; camera: Camera; turn: number; tilt: number; lean: [low: number, high: number]; spin: number; size(aspect: number): void; step(seconds: number): void; touch(x: number, y: number): void }

const HASH = `
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float hash(vec3 p) { p = fract(p * .1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) { float s = 0., a = .5; for (int i = 0; i < 4; i++) { s += a * noise(p); p = p * 2.03 + 17.1; a *= .5; } return s; }
`

/** A black hole. Each ray is bent step by step as light is near one, so the far side of the disc shows above and below the shadow. */
const HOLE = `${HASH}
uniform float time, aspect, fly; uniform vec2 look; uniform vec4 touch[4]; varying vec2 at;
vec3 disc(vec2 p, float away, vec3 way) {
  float speed = 2.6 / pow(away, 1.5) * 2.2;
  float angle = atan(p.y, p.x);
  // Two copies of the pattern, that take turns, so that it never winds up.
  vec3 sum = vec3(0.); float heat = 0.;
  for (int i = 0; i < 2; i++) {
    float phase = fract(time * .11 + float(i) * .5), weight = 1. - abs(phase * 2. - 1.);
    float a = angle + speed * (phase - .5) * 9.;
    vec2 q = vec2(cos(a), sin(a)) * away;
    float streak = fbm(vec2(away * 5.5 + fbm(q * .6) * 2.2, a * 1.6 + 9. * float(i)));
    heat += weight * (.05 + 2.7 * pow(streak * 1.36, 4.6) + .9 * pow(noise(q * 2.6 + float(i) * 7.), 6.));
  }
  for (int i = 0; i < 4; i++) {
    float age = time - touch[i].z;
    if (age > 3.) continue;
    float ring = length(p - touch[i].xy) - age * 3.;
    heat += 3. * exp(-age * 1.4) * exp(-ring * ring * 5.);
  }
  float edge = smoothstep(2.55, 3.1, away) * smoothstep(11.5, 6., away);
  // The side that comes towards one is brighter and bluer.
  vec2 along = normalize(vec2(-p.y, p.x));
  float towards = dot(vec3(along.x, 0., along.y), way) * .62 / sqrt(max(.4, away * .36));
  float beam = pow(1. / (1. + towards), 2.3);
  float hot = clamp(1.5 - (away - 2.6) * .19, 0., 1.6) * mix(1., beam, .45);
  sum = mix(vec3(.75, .05, .015), vec3(1., .33, .05), smoothstep(.15, .7, hot));
  sum = mix(sum, vec3(1., .78, .42), smoothstep(.65, 1.15, hot));
  sum = mix(sum, vec3(.72, .86, 1.), smoothstep(1.2, 1.9, hot));
  return sum * heat * edge * beam * .74 / (1. + (away - 2.6) * .13);
}
vec3 stars(vec3 d) {
  vec3 q = d * 38., c = floor(q); float h = hash(c);
  float spot = smoothstep(.36, .0, length(fract(q) - .5));
  float mist = fbm(d.xy * 2.6 + d.z * 1.7);
  return vec3(.75, .85, 1.) * step(.972, h) * spot * (.4 + .6 * sin(time * 2. + h * 900.)) + vec3(.06, .015, .13) * pow(mist, 4.) * 1.6;
}
void main() {
  bool wide = aspect > 1.15;
  vec2 p = (at - (wide ? vec2(.655, .56) : vec2(.5, .68))) * vec2(aspect, 1.) * (wide ? 2.12 : 2.75 / max(aspect, .4) * .62);
  // It falls towards the hole and away again, through the plane of the disc, and rolls.
  float far = 15.5 - fly * (1.7 - 2.6 * cos(time * .52));
  float a = look.x + fly * .5 * sin(time * .23), b = look.y + fly * .34 * sin(time * .41);
  vec3 eye = far * vec3(sin(a) * cos(b), sin(b), cos(a) * cos(b));
  vec3 f = -normalize(eye), r = normalize(cross(f, normalize(vec3(.26 * cos(a) + fly * .42 * sin(time * .33) * cos(a), 1., -(.26 + fly * .42 * sin(time * .33)) * sin(a)) + vec3(0., 0., 1e-4)))), u = cross(r, f);
  vec3 way = normalize(f * 1.95 + r * p.x + u * p.y), v = way, x = eye;
  vec3 h = cross(x, v); float h2 = dot(h, h);
  vec3 colour = vec3(0.); float left = 1.; bool lost = false;
  for (int i = 0; i < 130; i++) {
    float r2 = dot(x, x), away = sqrt(r2);
    if (away < 1.02) { lost = true; break; }
    if (away > 26. && dot(x, v) > 0.) break;
    float step = clamp(away * .085, .045, .9);
    vec3 before = x;
    v += -1.5 * h2 * x / (r2 * r2 * away) * step;
    x += v * step;
    if (before.y * x.y < 0.) {
      vec3 hit = mix(before, x, before.y / (before.y - x.y));
      float d = length(hit.xz);
      if (d > 2.5 && d < 12.6) { vec3 it = disc(hit.xz, d, normalize(v)); colour += it * left; left *= clamp(1. - dot(it, vec3(.5)), .12, 1.); }
    }
    // The glow of light that nearly stays.
    colour += vec3(1., .5, .18) * left * .0035 / (.05 + abs(away - 1.52)) * step;
  }
  if (!lost) colour += stars(normalize(v)) * left;
  colour *= wide ? mix(.18, 1., smoothstep(.02, .47, at.x + (at.y > .62 ? .16 : 0.) * smoothstep(.6, .8, at.y))) : mix(.2, 1., smoothstep(.42, .56, at.y));
  gl_FragColor = vec4(1. - exp(-colour * 1.5), 1.);
}`

/** A flight up a river between the walls of a gorge, low over the rapids, towards the sun. */
const GORGE = `${HASH}
uniform float time, aspect, fly; uniform vec2 look; uniform vec4 touch[4]; varying vec2 at;
float path(float z) { return sin(z * .085) * 3.4 + sin(z * .19 + 1.3) * 1.3; }
float wall(vec3 p) {
  float x = abs(p.x - path(p.z)), rough = fbm(p.xz * .34 + 3.) ;
  float gap = 1.9 + .7 * sin(p.z * .23) + 1.1 * rough;
  float rise = smoothstep(gap, gap + 3.4, x);
  // Ledges, as water leaves them.
  float h = rise * (3.4 + 7.5 * fbm(p.xz * .11 + 9.)) + (rough - .45) * 1.5 * rise;
  return h + .28 * sin(h * 4.2) - .35;
}
float swell(vec2 p) {
  float down = time * 5.2;
  return .16 * noise(vec2(p.x * 1.5, p.y * .8 + down * .55)) + .1 * noise(vec2(p.x * 3.6 + 4., p.y * 1.7 + down)) + .1 * sin(p.y * 1.1 + down * .4 + sin(p.x * 1.4) * 1.5);
}
vec3 sky(vec3 d) {
  float up = max(d.y, 0.);
  vec3 c = mix(vec3(1., .36, .1), vec3(.34, .07, .3), smoothstep(0., .22, up)); c = mix(c, vec3(.018, .025, .13), smoothstep(.12, .6, up));
  vec3 s = normalize(vec3(.05, .1, 1.)); float n = max(dot(d, s), 0.);
  c += vec3(1., .5, .16) * pow(n, 26.) * .7; c = mix(c, vec3(1.7, 1.35, .8), smoothstep(.9945, .9962, n));
  c += vec3(.4, .13, .14) * smoothstep(.45, .8, fbm(vec2(d.x / (up + .14) * 1.1, 1. / (up + .14) * .5 + time * .12))) * smoothstep(.02, .15, up);
  return c + vec3(.7, .8, 1.) * step(.992, hash(floor(d * 60.))) * smoothstep(.35, .7, up) * .6;
}
void main() {
  bool wide = aspect > 1.15;
  vec2 p = (at - (wide ? vec2(.63, .5) : vec2(.5, .64))) * vec2(aspect, 1.) * 2.;
  // Faster and slower, now just over the water, now up between the ledges.
  float z = time * (7.5 + fly * 3.) + fly * 6. * sin(time * .5), soar = fly * pow(.5 + .5 * sin(time * .47 - 1.), 2.);
  vec3 eye = vec3(path(z) + .3 * sin(time * .9), 1.05 - fly * .2 + .22 * sin(time * 1.3) + soar * 2.3 + look.y * 2.2, z);
  vec3 to = vec3(mix(path(z + 9.), eye.x, .25), 1.25 + soar * .5 + look.y * .5, z + 9.);
  vec3 f = normalize(to - eye); float bank = (path(z + 6.) - path(z)) * -(.09 + fly * .1) + look.x * .25;
  vec3 r = normalize(cross(vec3(sin(bank), cos(bank), 0.), f)), u = cross(f, r);
  vec3 d = normalize(f * 1.35 + r * (p.x + look.x * .9) + u * p.y);
  vec3 sun = normalize(vec3(.05, .22, 1.));
  float t = .15, hit = 0.; vec3 x;
  for (int i = 0; i < 110; i++) {
    x = eye + d * t;
    float g = x.y - max(wall(x), 0.);
    if (g < .012 * t) { hit = 1.; break; }
    if (t > 58. || x.y > 13.) break;
    t += max(.03, g * .42);
  }
  vec3 colour = sky(d);
  if (hit > .5) {
    vec3 lit;
    if (wall(x) < .03) {
      vec2 e = vec2(.06, 0.); vec2 q = x.xz;
      vec3 n = normalize(vec3(swell(q - e.xy) - swell(q + e.xy), e.x * 1.15, swell(q - e.yx) - swell(q + e.yx)));
      vec3 back = reflect(d, n); back.y = abs(back.y);
      float side = abs(x.x - path(x.z)), down = time * 5.2;
      float streak = fbm(vec2(x.x * 2.4 + noise(q * .8), x.z * .42 + down * .5)) + .35 * swell(q) * 2.;
      float foam = smoothstep(.66, .84, streak + .2 * smoothstep(1.2, 2.8, side));
      foam += smoothstep(.76, .9, noise(vec2(x.x * 5., x.z * 1.6 + down * 1.3))) * .5;
      for (int i = 0; i < 4; i++) { float age = time - touch[i].z; if (age < 2.5) { float ring = length(at - touch[i].xy) - age * .3; foam += 1.6 * exp(-age * 1.8) * exp(-ring * ring * 1400.); } }
      lit = mix(vec3(.0, .07, .16), sky(back) * .62, .16 + .5 * pow(1. - max(dot(-d, n), 0.), 3.));
      lit += vec3(.0, .16, .2) * (.4 + swell(q) * 2.2);
      lit = mix(lit, vec3(.72, .74, .74), clamp(foam, 0., 1.) * .92) + vec3(1., .6, .25) * pow(max(dot(back, sun), 0.), 60.) * .7;
    } else {
      vec2 e = vec2(.09, 0.);
      vec3 n = normalize(vec3(wall(x - e.xyy) - wall(x + e.xyy), e.x * 2., wall(x - e.yyx) - wall(x + e.yyx)));
      float lay = .5 + .5 * sin(x.y * 5. + fbm(x.xz * .6) * 5.);
      vec3 stone = mix(vec3(.11, .06, .17), vec3(.62, .2, .13), lay * .55 + .35 * fbm(x.xz * 1.5));
      stone = mix(stone, vec3(.06, .32, .22), smoothstep(.72, .95, n.y) * .8);
      lit = stone * (.24 + 1.9 * max(dot(n, sun), 0.) + .55 * max(n.y, 0.)) + vec3(1., .42, .15) * pow(1. - max(dot(-d, n), 0.), 4.) * .5;
      lit += vec3(.7, .8, .9) * smoothstep(.55, .0, x.y) * .55 * noise(vec2(x.z * 3. + time * 6., x.y * 4.));
    }
    colour = mix(colour, lit, exp(-t * t * .00085));
  }
  // Spray that flies past.
  for (int i = 0; i < 3; i++) {
    float k = float(i), depth = fract(k * .333 + time * 1.1); vec2 q = p * mix(9., 1.2, depth) + k * 13.; vec2 c = floor(q);
    colour += vec3(1., .9, .8) * step(.955, hash(c + floor(time * 1.1 + k * .333) * 7.)) * smoothstep(.2, .02, length(fract(q) - .5)) * depth * smoothstep(.25, -.3, p.y) * 1.2;
  }
  colour *= wide ? mix(.05, 1., smoothstep(.12, .56, at.x + smoothstep(.62, .9, at.y) * .3)) : mix(.08, 1., smoothstep(.4, .56, at.y));
  gl_FragColor = vec4(1. - exp(-colour * 1.35), 1.);
}`

function shader(code: string, fly: number, first: { tilt: number; lean: [number, number]; spin: number }, place: (x: number, y: number, aspect: number) => [number, number]): World {
  const scene = new Scene()
  const uniforms = { time: { value: 0 }, aspect: { value: 1 }, fly: { value: fly }, look: { value: new Vector2() }, touch: { value: Array.from({ length: 4 }, () => new Vector4(0, 0, -99, 0)) } }
  const vertexShader = 'varying vec2 at; void main() { at = uv; gl_Position = vec4(position.xy, 0., 1.); }'
  const all = new Mesh(new PlaneGeometry(2, 2), new ShaderMaterial({ uniforms, vertexShader, fragmentShader: code, depthTest: false }))
  all.frustumCulled = false
  scene.add(all)
  let next = 0
  return {
    scene, camera: new OrthographicCamera(), turn: 0, ...first,
    size: (aspect) => (uniforms.aspect.value = aspect),
    step(seconds) {
      uniforms.time.value = seconds
      uniforms.look.value.set(this.turn, this.tilt)
    },
    touch(x, y) {
      uniforms.touch.value[next++ % 4]!.set(...place(x, y, uniforms.aspect.value), uniforms.time.value, 0)
    },
  } // prettier-ignore
}

/** `coarse`: a quarter of the pixels, for machines without a GPU. */
export type Stage = { coarse: boolean;  worlds: Record<string, World>; size(cols: number, rows: number, aspect: number): void; paint(name: string, seconds: number): Uint8Array }

/** Null if there is no WebGL. */
/** `fly`: how much the camera moves by itself, up to 1. `lost`: the browser took WebGL back, as phones do that are short of memory. */
export function stage(fly: number, lost: () => void): Stage | null {
  let renderer: WebGLRenderer
  try {
    renderer = new WebGLRenderer({ antialias: false })
  } catch {
    return null
  }
  renderer.domElement.addEventListener('webglcontextlost', lost)
  const worlds: Record<string, World> = {
    hole: shader(HOLE, fly, { tilt: 0.14, lean: [-0.6, 1.2], spin: 0.05 }, (x, y, aspect) => {
      const wide = aspect > 1.15
      return [(x - (wide ? 0.655 : 0.5)) * aspect * 15, (y - (wide ? 0.44 : 0.32)) * 24]
    }),
    gorge: shader(GORGE, fly, { tilt: 0, lean: [-0.25, 1.6], spin: 0 }, (x, y) => [x, 1 - y]),
    peaks: island(fly),
  }
  // Browsers say so if they draw WebGL with the processor.
  const probe = document.createElement('canvas').getContext('webgl2', { failIfMajorPerformanceCaveat: true })
  probe?.getExtension('WEBGL_lose_context')?.loseContext()
  let target = new WebGLRenderTarget(2, 2)
  let pixels = new Uint8Array(16)
  let few = pixels
  return {
    worlds,
    coarse: !probe,
    size(cols, rows, aspect) {
      target.dispose()
      const less = this.coarse ? 2 : 1
      target = new WebGLRenderTarget((cols * 2) / less, (rows * 4) / less)
      few = new Uint8Array(this.coarse ? cols * rows * 8 : 0)
      pixels = new Uint8Array(cols * rows * 32)
      for (const world of Object.values(worlds)) world.size(aspect)
    },
    paint(name, seconds) {
      const world = worlds[name]!
      world.step(seconds)
      renderer.setRenderTarget(target)
      renderer.render(world.scene, world.camera)
      renderer.readRenderTargetPixels(target, 0, 0, target.width, target.height, few.length ? few : pixels)
      if (few.length) {
        const [from, to] = [new Uint32Array(few.buffer), new Uint32Array(pixels.buffer)]
        const across = target.width * 2
        for (let at = 0; at < to.length; at++) to[at] = from[((at / across) >> 1) * target.width + ((at % across) >> 1)]!
      }
      return pixels
    },
  }
}
