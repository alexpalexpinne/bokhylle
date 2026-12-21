# Household bookcase

An Anatomy Figure explaining one household collection and separate personal
shelves. Selecting a fictional reader reveals the books available to that
profile, marks that reader's private compartment, and highlights the books on
their personal shelf. The shelf is a card drawer: its two index cards refer to
books in the bookcase, because shelving a book does not duplicate the stored
file or transfer ownership. Nora's Library shows only her assigned books; the
illustration does not represent catalogue search.

The geometry is built once with the MIT-licensed Anatomy SVG kit, retrieved
from https://github.com/wheresryan22/anatomy on 2026-11-13. Its unmodified
`kit/iso-kit.mjs` and license are vendored here so regeneration needs no network
or installed skill. The drawing and interaction are specific to Bokhylle.

Parts, before geometry:

- Bookcase: four feet, plinth, bottom shelf, back, two side panels, middle shelf,
  top, lower divider, eight shelf supports, and a small maker's plate.
- Five library books: back cover, pages, front cover, spine, and two binding
  bands each. Printed spine rules end within their label plates.
- Three standing shelf signs: a base and plate each, printed with a shared
  (two people) or private (lock) glyph drawn for this figure. They echo the
  app's sharing markers; the signs for private compartments appear only for
  their owner.
- Personal shelf card drawer: bottom, two sides, back, front panel with a label
  holder and pull, four pads, and two tabbed index cards with printed rules.

There are no pipes, cables, or turned parts. Geometry stays fixed; a short
opacity transition on the cards and private sign follows profile selection,
and reduced motion changes the view immediately. No autoplay or animation
loop runs while reading.

Regenerate both copies of the shared module:

```sh
node scripts/illustrations/build-household-bookcase.mjs
```

The React Help guide loads the module only when opened. The static website
loads the same module as an enhancement to ordinary explanatory text, with
`data-drawing="false"` so it shows the reader controls and lists without the
drawing. Both use
only fictional data and inherit the surrounding Paper or Ink colors.
