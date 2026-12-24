// The sun, the moon and the five peaks, as a small world of three.js. After the screen behind the throne of Joseon's kings.

import {
  AmbientLight, BufferAttribute, BufferGeometry, Color, ConeGeometry, CylinderGeometry, DirectionalLight, DoubleSide, Group, InstancedMesh, Matrix4, Mesh,
  MeshBasicMaterial, MeshStandardMaterial, PerspectiveCamera, PlaneGeometry, Scene, SphereGeometry,
} from 'three' // prettier-ignore
import type { World } from './stage'

const PEAKS = [[0, -0.15, 3.5, 0.66], [-1.15, 0.1, 2.6, 0.54], [1.15, 0.1, 2.6, 0.54], [-2.1, 0.5, 1.8, 0.45], [2.1, 0.5, 1.8, 0.45]] as const // prettier-ignore
const SIZE = 3.7

const hash = (x: number, z: number) => {
  const it = Math.sin(x * 127.1 + z * 311.7) * 43758.5453
  return it - Math.floor(it)
}
const noise = (x: number, z: number) => {
  const i = Math.floor(x), j = Math.floor(z), u = x - i, v = z - j // prettier-ignore
  const a = u * u * (3 - 2 * u), b = v * v * (3 - 2 * v) // prettier-ignore
  return (hash(i, j) * (1 - a) + hash(i + 1, j) * a) * (1 - b) + (hash(i, j + 1) * (1 - a) + hash(i + 1, j + 1) * a) * b
}
function ground(x: number, z: number): number {
  let most = -0.35
  for (const [px, pz, top, wide] of PEAKS) {
    const away = Math.hypot(x - px, (z - pz) * 1.15) / wide
    const angle = Math.atan2(z - pz, x - px)
    const ridge = 1 + 0.13 * Math.cos(angle * 5 + px * 3) + 0.06 * Math.cos(angle * 11 + top)
    most = Math.max(most, top * Math.exp(-Math.pow(away * ridge, 1.45) * 0.78) - 0.2)
  }
  return most + (most > -0.2 ? (noise(x * 5, z * 5) - 0.5) * 0.17 : 0)
}

export function island(fly: number): World {
  const scene = new Scene()
  scene.background = new Color(0x06070b)
  const camera = new PerspectiveCamera(33, 1, 0.1, 60)
  const world = new Group()
  scene.add(world)

  // The rock.
  const land = new PlaneGeometry(6.4, 4.4, 150, 110).rotateX(-Math.PI / 2)
  const spots = land.getAttribute('position') as BufferAttribute
  const paints = new Float32Array(spots.count * 3)
  const azure = new Color(0x2a62d8), jade = new Color(0x1fa577), lichen = new Color(0xd9c66a), pale = new Color(0xe8f4e0) // prettier-ignore
  for (let i = 0; i < spots.count; i++) {
    const x = spots.getX(i), z = spots.getZ(i), y = ground(x, z) // prettier-ignore
    spots.setY(i, y)
    const at = y / 2.9 + (noise(x * 3, z * 3) - 0.5) * 0.3
    const it = at < 0.42 ? lichen.clone().lerp(jade, Math.max(0, at / 0.42)) : jade.clone().lerp(azure, Math.min(1, (at - 0.42) / 0.3))
    if (at > 0.94) it.lerp(pale, Math.min(1, (at - 0.94) * 8))
    it.toArray(paints, i * 3)
  }
  land.setAttribute('color', new BufferAttribute(paints, 3))
  const rock = land.toNonIndexed()
  rock.computeVertexNormals()
  world.add(new Mesh(rock, new MeshStandardMaterial({ vertexColors: true, roughness: 0.9, flatShading: true })))

  // The water: a disc of rings, moved on the processor.
  const rings = 46, around = 110 // prettier-ignore
  const sea = new BufferGeometry()
  const places = new Float32Array((rings + 1) * around * 3)
  const shades = new Float32Array(places.length)
  const index: number[] = []
  for (let r = 0; r < rings; r++)
    for (let a = 0; a < around; a++) {
      const b = (a + 1) % around
      index.push(r * around + a, r * around + b, (r + 1) * around + a, r * around + b, (r + 1) * around + b, (r + 1) * around + a)
    }
  sea.setIndex(index)
  sea.setAttribute('position', new BufferAttribute(places, 3))
  sea.setAttribute('color', new BufferAttribute(shades, 3))
  const water = new Mesh(sea, new MeshStandardMaterial({ vertexColors: true, roughness: 0.32, metalness: 0.15, side: DoubleSide }))
  water.frustumCulled = false
  world.add(water)
  const rim = new Mesh(new CylinderGeometry(SIZE, SIZE * 0.72, 0.75, 72, 1, true), new MeshStandardMaterial({ color: 0x0c4a9e, roughness: 0.7, flatShading: true }))
  rim.position.y = -0.4
  world.add(rim)

  const touches: { x: number; z: number; at: number }[] = []
  let clock = 0
  const swell = (x: number, z: number, seconds: number) => {
    let it = 0.045 * Math.sin(x * 2.6 + seconds * 1.5) + 0.035 * Math.sin(z * 4.1 - seconds * 1.9 + x) + 0.02 * Math.sin((x - z) * 7 + seconds * 2.7)
    for (const touch of touches) {
      const age = seconds - touch.at
      const off = Math.hypot(x - touch.x, z - touch.z) - age * 1.7
      it += 0.2 * Math.exp(-age * 1.5) * Math.exp(-off * off * 14) * Math.cos(off * 9)
    }
    return it
  }
  const deep = new Color(0x0b3f96), shoal = new Color(0x2f9bd6), foam = new Color(0xf6fff8), mixed = new Color() // prettier-ignore

  // The falls: drops that run down two gorges, and the spray at their feet.
  const drops = 520
  const fall = new InstancedMesh(new SphereGeometry(0.036, 5, 4), new MeshBasicMaterial({ color: 0xf2fbff }), drops)
  fall.frustumCulled = false
  world.add(fall)
  // Pines.
  const trunks = new MeshStandardMaterial({ color: 0xd8432b, roughness: 0.8 }), needles = new MeshStandardMaterial({ color: 0x35c07c, roughness: 0.9, flatShading: true }) // prettier-ignore
  for (const [x, z, tall] of [[-2.75, 1.15, 0.95], [-2.3, 1.45, 0.7], [2.75, 1.15, 0.95], [2.3, 1.45, 0.7], [-0.62, 1.25, 0.55], [0.62, 1.25, 0.55]] as const) {
    const tree = new Group()
    const trunk = new Mesh(new CylinderGeometry(0.035, 0.06, tall, 6), trunks)
    trunk.position.y = tall / 2
    tree.add(trunk)
    for (let i = 0; i < 3; i++) {
      const crown = new Mesh(new ConeGeometry(0.36 - i * 0.08, 0.26, 9), needles)
      crown.position.y = tall * (0.62 + i * 0.24)
      tree.add(crown)
    }
    const islet = new Mesh(new SphereGeometry(0.34, 9, 6), new MeshStandardMaterial({ color: 0xc9b660, roughness: 1, flatShading: true }))
    islet.scale.y = 0.42
    tree.add(islet)
    tree.position.set(x, 0, z)
    world.add(tree)
  }
  const sun = new Mesh(new SphereGeometry(0.42, 32, 20), new MeshBasicMaterial({ color: 0xff4a2a }))
  const moon = new Mesh(new SphereGeometry(0.36, 32, 20), new MeshBasicMaterial({ color: 0xfff6dc }))
  scene.add(sun, moon)
  const day = new DirectionalLight(0xffd2a8, 4.6), night = new DirectionalLight(0x8fb4ff, 1.7) // prettier-ignore
  scene.add(day, night, new AmbientLight(0x7fa0e0, 0.6))

  // Stars, far behind.
  const stars = new InstancedMesh(new SphereGeometry(0.05, 4, 3), new MeshBasicMaterial({ color: 0xffffff }), 260)
  const shine = new Color()
  for (let i = 0; i < 260; i++) {
    const place = new Matrix4().makeScale(0.5 + hash(i, 1), 0.5 + hash(i, 1), 1).setPosition((hash(i, 2) - 0.5) * 52, hash(i, 3) * 26 - 9, -16 - hash(i, 4) * 6)
    stars.setMatrixAt(i, place)
    stars.setColorAt(i, shine.setHSL(0.55 + hash(i, 5) * 0.12, 0.5, 0.25 + hash(i, 6) * 0.45))
  }
  scene.add(stars)

  const matrix = new Matrix4()
  const it: World = {
    scene,
    camera,
    turn: 0,
    tilt: 0.3,
    lean: [0.12, 1.2],
    spin: 0.12 + fly * 0.14,
    size(aspect) {
      camera.aspect = aspect
      // On a wide screen it stands to the right of the words, on a narrow one above them.
      const wide = aspect * 1000
      if (aspect > 1.15) camera.setViewOffset(wide, 1000, -wide * 0.19, 0, wide, 1000)
      else camera.setViewOffset(wide, 1000, 0, 170, wide, 1000)
      camera.updateProjectionMatrix()
    },
    touch(x, y) {
      // On the water, about where the pointer is.
      const angle = it.turn
      const px = (x - (camera.aspect > 1.15 ? 0.7 : 0.5)) * 7.4 * camera.aspect, pz = (y - (camera.aspect > 1.15 ? 0.6 : 0.42)) * 16 // prettier-ignore
      touches.push({ x: px * Math.cos(angle) - pz * Math.sin(angle), z: px * Math.sin(angle) + pz * Math.cos(angle), at: clock })
      if (touches.length > 6) touches.shift()
    },
    step(seconds) {
      clock = seconds
      while (touches[0] && seconds - touches[0].at > 3) touches.shift()
      for (let r = 0, at = 0; r <= rings; r++) {
        const away = (r / rings) * SIZE
        for (let a = 0; a < around; a++, at += 3) {
          const angle = (a / around) * Math.PI * 2
          const x = Math.cos(angle) * away, z = Math.sin(angle) * away // prettier-ignore
          const y = swell(x, z, seconds)
          places[at] = x
          places[at + 1] = y
          places[at + 2] = z
          const shore = Math.max(0, 1 - Math.abs(ground(x, z) + 0.04) * 5)
          const wave = Math.sin(away * 9 - seconds * 1.6 + Math.sin(angle * 7) * 0.8)
          mixed.copy(deep).lerp(shoal, 0.5 + y * 5 + wave * 0.16)
          mixed.lerp(foam, Math.min(1, Math.max(0, y * 9 - 0.42) + (wave > 0.86 ? 0.45 : 0) + shore * (0.35 + 0.3 * Math.sin(seconds * 2 + angle * 9)) + (r === rings ? 0.7 : 0)))
          mixed.toArray(shades, at)
        }
      }
      sea.attributes.position!.needsUpdate = true
      sea.attributes.color!.needsUpdate = true
      sea.computeVertexNormals()
      for (let i = 0; i < drops; i++) {
        const side = i % 2 ? 1 : -1
        const at = (hash(i, 3) + seconds * (0.5 + 0.15 * hash(i, 9))) % 1
        const wide = (hash(i, 5) - 0.5) * (0.12 + at * 0.16)
        const x = side * (0.6 + at * 0.03) + wide, z = 0.02 + at * 1.0 // prettier-ignore
        const y = at < 0.92 ? Math.max(ground(x, z), 1.05 * (1 - at) * (1 - at * 0.35)) + 0.04 : 0.05 + 0.25 * hash(i, 11) * Math.sin(((at - 0.92) / 0.08) * Math.PI)
        matrix.makeTranslation(x + (at > 0.92 ? wide * 2.5 : 0), y, z)
        fall.setMatrixAt(i, matrix)
      }
      fall.instanceMatrix.needsUpdate = true
      world.rotation.y = it.turn
      const orbit = seconds * 0.11 + 0.35
      sun.position.set(Math.cos(orbit) * 4.1, 2.9 + Math.sin(orbit * 2) * 0.35, Math.sin(orbit) * 2.6 - 0.6)
      moon.position.set(-Math.cos(orbit) * 4.1, 3 - Math.sin(orbit * 2) * 0.35, -Math.sin(orbit) * 2.6 - 0.6)
      day.position.copy(sun.position).setZ(sun.position.z + 3.2)
      night.position.copy(moon.position).setZ(moon.position.z + 3)
      const far = camera.aspect > 1.15 ? Math.max(12.2, 19.5 / camera.aspect) : 13.6 / camera.aspect
      // Down to the water and close, then up and back.
      const near = far * (1 - fly * (0.12 - 0.17 * Math.sin(seconds * 0.55)))
      const tilt = Math.max(0.05, it.tilt + fly * 0.27 * Math.sin(seconds * 0.55 + 0.5))
      const aside = fly * 0.22 * Math.sin(seconds * 0.37)
      camera.position.set(Math.sin(aside) * near, Math.sin(tilt) * near + 0.6, Math.cos(tilt) * Math.cos(aside) * near)
      camera.up.set(fly * 0.12 * Math.sin(seconds * 0.43), 1, 0)
      camera.lookAt(0, 1.05, 0)
    },
  }
  return it
}
