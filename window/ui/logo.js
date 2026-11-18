// Landing WaveKanjiLogo, ink fill only — local Shippori, no wave texture, no https.
(function () {
  const GLYPH = "海";
  const FONT = '"Shippori Mincho"';
  const INK = [11, 29, 51];
  const VIEW_X = -0.04;
  const VIEW_Y = -0.3;
  const VIEW_SPAN = 1.38;

  function smoothstep(a, b, x) {
    const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
    return t * t * (3 - 2 * t);
  }

  function displacement(x, y) {
    const h = 1 - y;
    const curl = 0.18 * smoothstep(0.65, 1.05, x) * h * h * h;
    const rise = 0.3 * smoothstep(0, 0.8, x) * (0.35 + 0.65 * h);
    const dx = 0.2 * h * h + 0.06 * Math.sin(Math.PI * h) * x - 0.25 * curl;
    const dy = curl - rise;
    return [dx, dy];
  }

  function invert(u, v) {
    let x = u;
    let y = v;
    for (let i = 0; i < 8; i++) {
      const [dx, dy] = displacement(x, y);
      x = u - dx;
      y = v - dy;
    }
    return [x, y];
  }

  function renderGlyphMask(n) {
    const canvas = document.createElement("canvas");
    canvas.width = n;
    canvas.height = n;
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      return null;
    }
    ctx.font = "800 200px " + FONT;
    const m = ctx.measureText(GLYPH);
    const w = m.actualBoundingBoxLeft + m.actualBoundingBoxRight;
    const h = m.actualBoundingBoxAscent + m.actualBoundingBoxDescent;
    if (!w || !h) {
      return null;
    }
    ctx.scale(n / w, n / h);
    ctx.fillStyle = "#000";
    ctx.fillText(GLYPH, m.actualBoundingBoxLeft, m.actualBoundingBoxAscent);
    return ctx.getImageData(0, 0, n, n).data;
  }

  function sampleAlpha(mask, n, x, y) {
    if (x < 0 || y < 0 || x > 1 || y > 1) {
      return 0;
    }
    const fx = x * n - 0.5;
    const fy = y * n - 0.5;
    const x0 = Math.max(0, Math.min(n - 1, Math.floor(fx)));
    const y0 = Math.max(0, Math.min(n - 1, Math.floor(fy)));
    const x1 = Math.min(n - 1, x0 + 1);
    const y1 = Math.min(n - 1, y0 + 1);
    const tx = Math.min(1, Math.max(0, fx - x0));
    const ty = Math.min(1, Math.max(0, fy - y0));
    const a = (px, py) => mask[(py * n + px) * 4 + 3];
    const top = a(x0, y0) * (1 - tx) + a(x1, y0) * tx;
    const bottom = a(x0, y1) * (1 - tx) + a(x1, y1) * tx;
    return top * (1 - ty) + bottom * ty;
  }

  function drawWarped(canvas, px) {
    const n = Math.max(64, px * 2);
    const mask = renderGlyphMask(n);
    if (!mask) {
      return;
    }
    const off = document.createElement("canvas");
    off.width = px;
    off.height = px;
    const offCtx = off.getContext("2d");
    if (!offCtx) {
      return;
    }
    const out = offCtx.createImageData(px, px);
    const [r, g, b] = INK;
    const offsets = [0.25, 0.75];

    for (let j = 0; j < px; j++) {
      for (let i = 0; i < px; i++) {
        let alpha = 0;
        for (const oy of offsets) {
          for (const ox of offsets) {
            const u = VIEW_X + ((i + ox) / px) * VIEW_SPAN;
            const v = VIEW_Y + ((j + oy) / px) * VIEW_SPAN;
            const [x, y] = invert(u, v);
            alpha += sampleAlpha(mask, n, x, y);
          }
        }
        alpha /= 4;
        const k = (j * px + i) * 4;
        out.data[k] = r;
        out.data[k + 1] = g;
        out.data[k + 2] = b;
        out.data[k + 3] = Math.round(alpha);
      }
    }
    offCtx.putImageData(out, 0, 0);

    const ctx = canvas.getContext("2d");
    if (!ctx) {
      return;
    }
    canvas.width = px;
    canvas.height = px;
    ctx.clearRect(0, 0, px, px);

    const glowCanvas = document.createElement("canvas");
    glowCanvas.width = px;
    glowCanvas.height = px;
    const gctx = glowCanvas.getContext("2d");
    if (gctx) {
      const grad = gctx.createLinearGradient(0, 0, 0, px);
      grad.addColorStop(0, "rgba(11,29,51,0.6)");
      grad.addColorStop(0.5, "rgba(11,29,51,0.32)");
      grad.addColorStop(1, "rgba(11,29,51,0.08)");
      gctx.fillStyle = grad;
      gctx.fillRect(0, 0, px, px);
      gctx.globalCompositeOperation = "destination-in";
      gctx.drawImage(off, 0, 0);
      gctx.globalCompositeOperation = "source-over";
      ctx.filter = "blur(" + Math.max(1, Math.round(px * 0.02)) + "px)";
      ctx.drawImage(glowCanvas, 0, 0);
      ctx.filter = "none";
    }
    ctx.drawImage(off, 0, 0);
  }

  function paintBrandLogo() {
    const canvas = document.getElementById("brand-logo");
    if (!canvas) {
      return;
    }
    const cssSize = 40;
    const px = Math.round(cssSize * Math.min(window.devicePixelRatio || 1, 3));
    const run = () => drawWarped(canvas, px);
    if (document.fonts && document.fonts.load) {
      document.fonts.load("800 200px " + FONT, GLYPH).then(run, run);
    } else {
      run();
    }
  }

  window.umiPaintBrandLogo = paintBrandLogo;
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", paintBrandLogo);
  } else {
    paintBrandLogo();
  }
})();
