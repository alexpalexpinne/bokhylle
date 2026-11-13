# Household bookcase

An Anatomy Figure explaining one household collection and separate personal
shelves. Selecting a fictional reader reveals the books available to that
profile and changes the two books in the personal shelf tray. Shelving a book
does not duplicate the stored file or transfer ownership. Nora's Library shows
only her assigned books; the illustration does not represent catalogue search.

The geometry is built once with the MIT-licensed Anatomy SVG kit, retrieved
from https://github.com/wheresryan22/anatomy on 2026-11-13. Its unmodified
`kit/iso-kit.mjs` and license are vendored here so regeneration needs no network
or installed skill. The drawing and interaction are specific to Bokhylle.

Parts, before geometry:

- Bookcase: four feet, plinth, bottom shelf, back, two side panels, middle shelf,
  top, lower divider, eight shelf supports, and a small maker's plate.
- Five library books: back cover, pages, front cover, spine, and two binding
  bands each. Printed spine rules end within their label plates.
- Personal shelf tray: bottom, two sides, front lip, backstop, four pads, and
  two visible books with separate covers, pages, and spines.
- Reading device: case, inset screen, bezel, and printed page rules.

There are no pipes, cables, or turned parts. Geometry stays fixed; a short
opacity transition follows profile selection, and reduced motion changes the
view immediately. No autoplay or animation loop runs while reading.

Regenerate both copies of the shared module:

```sh
node scripts/illustrations/build-household-bookcase.mjs
```

The React Help guide loads the module only when opened. The static website
loads the same module as an enhancement to ordinary explanatory text. Both use
only fictional data and inherit the surrounding Paper or Ink colors.
