import { readFileSync, writeFileSync } from 'node:fs'
import * as k from './vendor/anatomy/iso-kit.mjs'

const root = new URL('../../', import.meta.url)
// A tight frame keeps the drawing legible on phones; CSS caps its desktop height.
const width = 640
const height = 580
const P = k.fitProjection([
  ...k.boxCorners({ x: 0, y: 0, w: 220, d: 64, r: 1 }, 0, 246),
  ...k.boxCorners({ x: 302, y: 0, w: 154, d: 68, r: 1 }, 0, 68),
], width, height, { pad: 18, azimuth: 52, elevation: 25 })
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

// Self-drawn 24-unit glyphs that echo the app's private and shared markers.
const glyphs = {
  private: ['M7.5 11V7.5a4.5 4.5 0 0 1 9 0V11', 'M5 11h14v10H5z', 'M12 15v2.5'],
  shared: ['M12.6 8a3.6 3.6 0 1 1-7.2 0a3.6 3.6 0 1 1 7.2 0', 'M2.5 20.5a6.5 6.5 0 0 1 13 0', 'M15 4.6a3.6 3.6 0 0 1 0 6.8', 'M17.5 14.4a6.5 6.5 0 0 1 4 6.1'],
}
const glyphSvg = (kind, transform) =>
  `<g class="glyph" transform="${transform}">${glyphs[kind].map((d) => `<path d="${d}"/>`).join('')}</g>`

// A small standing sign marks the shelf that belongs to each sharing state.
function placard(x, z, plateWidth, kind, owner = '') {
  const size = 16
  const at = [x + (plateWidth - size) / 2, 52]
  const top = z + 2 + 22 - (22 - size) / 2
  const body = [
    box(x - 2, 46, z, plateWidth + 4, 8, 2, 'lo'),
    box(x, 50, z + 2, plateWidth, 2, 22, 'mid'),
    glyphSvg(kind, `${k.sideMatrix(at, top, P, 'left')} scale(${size / 24})`),
  ].join('')
  return `<g class="placard" data-placard="${kind}"${owner ? ` data-owner="${owner}"` : ''}>${body}</g>`
}

const library = [
  book(24, 12, 126, 26, 77, 'atlas'),
  book(62, 12, 126, 22, 86, 'garden'),
  book(96, 12, 126, 31, 70, 'lantern'),
  book(24, 12, 24, 28, 76, 'mira-private'),
  book(120, 12, 24, 30, 82, 'oskar-private'),
  placard(150, 126, 30, 'shared'),
  placard(58, 24, 30, 'private', 'mira'),
  placard(166, 24, 28, 'private', 'oskar'),
].join('')

const front = [
  box(213, 4, 18, 7, 60, 220),
  box(-2, -2, 238, 224, 68, 8, 'mid'),
  box(82, 64, 12, 54, .8, 4, 'lo'),
].join('')

// Index cards refer to books in the bookcase: a personal shelf holds no copies.
function card(x, y, tab) {
  const lines = [56, 51, 46, 41].map((z, index) => k.lineSvg(k.segment([x + 5, y + 1.25, z], [x + (index === 3 ? 38 : 57), y + 1.25, z], P), { tone: 'lo', free: true }))
  return [
    box(x, y, 10, 62, 1.2, 52, 'hi'),
    box(x + tab, y, 62, 18, 1.2, 6, 'hi'),
    ...lines,
  ].join('')
}

const drawer = [
  ...[308, 438].flatMap((x) => [7, 46].map((y) => box(x, y, 0, 10, 10, 5, 'lo'))),
  box(302, 0, 5, 154, 64, 5),
  box(302, 0, 10, 154, 4, 22),
  box(302, 4, 10, 4, 56, 18),
  `<g data-shelf-slot="0">${card(324, 24, 4)}</g>`,
  `<g data-shelf-slot="1">${card(356, 40, 40)}</g>`,
  box(452, 4, 10, 4, 56, 18),
  box(302, 60, 10, 154, 4, 22),
  box(357, 64, 20, 44, .8, 9, 'lo'),
  box(370, 64, 13, 18, 3, 3, 'hi'),
].join('')

const svg = k.figureSvg({ width, height,
  label: 'A household bookcase and a separate card drawer for one reader’s personal shelf.',
  body: [back, library, front, drawer],
})
const template = readFileSync(new URL('./household-bookcase.template.js', import.meta.url), 'utf8')
const module = template.replace('/* BOOKCASE_GEOMETRY */', `const drawing = ${JSON.stringify(svg)}\n`)
for (const path of ['frontend/src/illustrations/household-bookcase.js', 'website/assets/household-bookcase.js']) {
  writeFileSync(new URL(path, root), module)
}
console.log(`Household bookcase: ${parts} solids, two index cards and three sharing signs; wrote shared app and website modules.`)
