import { readFileSync, writeFileSync } from 'node:fs'
import * as k from './vendor/anatomy/iso-kit.mjs'

const root = new URL('../../', import.meta.url)
const P = k.fitProjection([
  ...k.boxCorners({ x: 0, y: 0, w: 220, d: 64, r: 1 }, 0, 246),
  ...k.boxCorners({ x: 302, y: 0, w: 154, d: 64, r: 1 }, 0, 95),
  ...k.boxCorners({ x: 358, y: 100, w: 60, d: 83, r: 1 }, 0, 7),
], 800, 400, { pad: 35, azimuth: 52, elevation: 25 })
let parts = 0
const box = (x, y, z, w, d, h, tone = 'mid', extra = '') => {
  parts += 1
  return k.solidSvg(k.slabOf({ x, y, w, d, r: .5 }, z, h, P, 3, .45), { tone, className: extra })
}
const rules = (x, y, z, width, count = 3) => Array.from({ length: count }, (_, i) =>
  k.lineSvg(k.segment([x, y, z - i * 3], [x + width * (i === count - 1 ? .7 : 1), y, z - i * 3], P), { tone: 'lo', free: true })).join('')

function book(x, y, z, width, height, key) {
  const body = [
    box(x, y, z, 1.5, 42, height, 'hi'),
    box(x + 1.5, y + 1, z + 1, width - 3, 39, height - 2, 'lo', 'book-pages'),
    box(x + width - 1.5, y, z, 1.5, 42, height, 'hi'),
    box(x, y + 40, z, width, 2, height, 'hi'),
    box(x, y + 42, z + 8, width, .7, 2, 'lo'),
    box(x, y + 42, z + height - 10, width, .7, 2, 'lo'),
    rules(x + 4, y + 42.8, z + height - 20, width - 8),
  ].join('')
  return `<g data-book="${key}" class="book">${body}</g>`
}

const back = [
  ...[8, 194].flatMap((x) => [6, 47].map((y) => box(x, y, 0, 18, 11, 10, 'lo'))),
  box(0, 0, 10, 220, 64, 8, 'lo'),
  box(7, 0, 18, 206, 4, 220, 'lo'),
  box(0, 4, 18, 7, 60, 220),
  box(7, 4, 18, 206, 60, 6),
  box(107, 4, 24, 6, 60, 98),
  ...[12, 204].flatMap((x) => [12, 46].flatMap((y) => [116, 230].map((z) => box(x, y, z, 4, 7, 4, 'lo')))),
  box(7, 4, 120, 206, 60, 6),
].join('')

const library = [
  book(24, 12, 126, 26, 77, 'atlas'),
  book(62, 12, 126, 22, 86, 'garden'),
  book(96, 12, 126, 31, 70, 'lantern'),
  book(24, 12, 24, 28, 76, 'mira-private'),
  book(140, 12, 24, 30, 82, 'oskar-private'),
].join('')

const front = [
  box(213, 4, 18, 7, 60, 220),
  box(-2, -2, 238, 224, 68, 8, 'mid'),
  box(82, 64, 12, 54, .8, 4, 'lo'),
].join('')

const tray = [
  ...[308, 438].flatMap((x) => [7, 46].map((y) => box(x, y, 0, 10, 10, 5, 'lo'))),
  box(302, 0, 5, 154, 64, 5),
  box(302, 0, 10, 154, 4, 14),
  box(302, 4, 10, 4, 56, 10),
  '<g data-shelf-slot="0"></g><g data-shelf-slot="1"></g>',
  box(452, 4, 10, 4, 56, 10),
  box(302, 60, 10, 154, 4, 8),
].join('')

const device = [
  box(358, 100, 0, 60, 83, 5, 'hi'),
  box(362, 104, 5, 52, 71, .8, 'lo'),
  box(366, 109, 5.8, 44, 61, .3, 'hi', 'reader-screen'),
  ...Array.from({ length: 9 }, (_, index) => k.lineSvg(k.lineOnTop([371, 116 + index * 5], [index === 8 ? 394 : 405, 116 + index * 5], 6.1, P), { tone: 'lo', free: true })),
].join('')

const svg = k.figureSvg({ width: 800, height: 400,
  label: 'A household bookcase, a separate personal shelf tray, and a reading device.',
  body: [back, library, front, tray, device],
})
const template = readFileSync(new URL('./household-bookcase.template.js', import.meta.url), 'utf8')
const positions = { atlas: [24, 12, 126], garden: [62, 12, 126], lantern: [96, 12, 126], 'mira-private': [24, 12, 24], 'oskar-private': [140, 12, 24] }
const offsets = Object.fromEntries(Object.entries(positions).map(([key, from]) => [key,
  [319, 359].map((x) => k.translateAlong(P, [x - from[0], 12 - from[1], 10 - from[2]])),
]))
const module = template.replace('/* BOOKCASE_GEOMETRY */', `const drawing = ${JSON.stringify(svg)}\nconst offsets = ${JSON.stringify(offsets)}\n`)
for (const path of ['frontend/src/illustrations/household-bookcase.js', 'website/assets/household-bookcase.js']) {
  writeFileSync(new URL(path, root), module)
}
console.log(`Household bookcase: ${parts + 12} visible solids including two shelf books; wrote shared app and website modules.`)
