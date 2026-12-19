// Run with Node and @resvg/resvg-js 2.6.2. macOS also builds the padded ICNS.
const fs = require('node:fs');
const { execFileSync } = require('node:child_process');
const { Resvg } = require('@resvg/resvg-js');
process.chdir(__dirname);

const icon = fs.readFileSync('icon.svg', 'utf8');
const tray = fs.readFileSync('tray.svg', 'utf8');
function png(svg, width) {
    return new Resvg(svg, { fitTo: { mode: 'width', value: width } }).render().asPng();
}
fs.writeFileSync('icon.png', png(icon, 256));
fs.writeFileSync('icon@512.png', png(icon, 512));
fs.writeFileSync('tray.png', png(tray, 32));

// ICO directory followed by one PNG per size. Zero denotes 256 pixels.
const sizes = [16, 24, 32, 48, 64, 128, 256];
const header = Buffer.alloc(6 + 16 * sizes.length);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(sizes.length, 4);
let offset = header.length;
const images = sizes.map((size, index) => {
    const data = png(icon, size);
    const entry = 6 + 16 * index;
    header[entry] = header[entry + 1] = size % 256;
    header.writeUInt16LE(1, entry + 4);
    header.writeUInt16LE(32, entry + 6);
    header.writeUInt32LE(data.length, entry + 8);
    header.writeUInt32LE(offset, entry + 12);
    offset += data.length;
    return data;
});
fs.writeFileSync('yoocli.ico', Buffer.concat([header, ...images]));

if (process.platform === 'darwin') {
    const dir = fs.mkdtempSync(require('node:path').join(require('node:os').tmpdir(), 'yoocli-'));
    const set = dir + '/YooCli.iconset';
    const padded = icon.replace(/(<svg[^>]*>)(.*)<\/svg>/s,
        '$1<g transform="translate(9 9) scale(.82)">$2</g></svg>');
    try {
        fs.mkdirSync(set);
        for (const size of [16, 32, 128, 256, 512]) {
            const base = set + '/icon_' + size + 'x' + size;
            fs.writeFileSync(base + '.png', png(padded, size));
            fs.writeFileSync(base + '@2x.png', png(padded, size * 2));
        }
        execFileSync('iconutil', ['-c', 'icns', set, '-o', 'YooCli.icns']);
    } finally {
        fs.rmSync(dir, { recursive: true });
    }
}
