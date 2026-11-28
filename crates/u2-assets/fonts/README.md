# Readable message font

`unscii-8-subset.hex` holds the printable ASCII glyphs of **unscii-8** by
Viznut (<http://viznut.fi/unscii/>, <https://github.com/viznut/unscii>,
file `fontfiles/unscii-8.hex`), unchanged, in the Unifont `.hex` format.
Unscii-8 is in the public domain (the author: "You can consider it Public
Domain (or CC-0)"); the GPL'd Unifont-derived variants are not used.

This is the font used for all engine text in every video mode
(CGA, EGA, Enhanced), except `--screenshot`, which stays on the
original 8×8 path. It is
drawn at 16×16 (each unscii-8 pixel becomes 2×2) on the 640×400
composite, not the IBM BIOS / VGA ROM font, which is not in this
repository.
