import { useEffect, useRef } from "react";
import type { DynamicBgEffect, ResolvedTheme } from "./appearance";

interface RainDrop {
  x: number;
  y: number;
  vx: number;
  vy: number;
  len: number;
  width: number;
  alpha: number;
  layer: 0 | 1 | 2;
  targetBottomOffset: number;
}

interface Ripple {
  x: number;
  y: number;
  rx: number;
  maxRx: number;
  alpha: number;
  ring2: boolean;
}

interface SplashDrop {
  x: number;
  y: number;
  vx: number;
  vy: number;
  alpha: number;
  r: number;
}

interface LightningBolt {
  points: Array<{ x: number; y: number }>;
  branches: Array<Array<{ x: number; y: number }>>;
  alpha: number;
  flash: number;
}

interface GlassDrop {
  x: number;
  y: number;
  r: number;
  vx: number;
  vy: number;
  maxVy: number;
  sliding: boolean;
  pauseTimer: number;
  burstTimer: number;
  jogTimer: number;
  alpha: number;
  beadDist: number;
  lastTrackX: number;
  lastTrackY: number;
}

interface WetTrackSeg {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  w: number;
  alpha: number;
}

interface GlassTrailBead {
  x: number;
  y: number;
  r: number;
  alpha: number;
}

interface SnowFlake {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  alpha: number;
  phase: number;
  swayAmp: number;
  swayFreq: number;
  rot: number;
  rotSpeed: number;
  crystal: boolean;
  layer: 0 | 1 | 2;
}

interface SnowPuff {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  maxR: number;
  alpha: number;
  mist: boolean;
}

interface SnowGlint {
  t: number; // 0..1 horizontal normalized position
  depthRatio: number; // 0 = right on crest, 1 = deeper in bank
  phase: number;
  speed: number;
  size: number;
  cross: boolean;
}

interface SnowGrain {
  t: number;
  depthRatio: number;
  r: number;
  alpha: number;
}

interface Star {
  nx: number;
  ny: number;
  r: number;
  baseAlpha: number;
  phase: number;
  speed: number;
  cross: boolean;
  hue: string;
}

interface Meteor {
  x: number;
  y: number;
  vx: number;
  vy: number;
  len: number;
  alpha: number;
  life: number;
  maxLife: number;
  cooldown: number;
  width: number;
  warm: boolean;
}

interface Spark {
  x: number;
  y: number;
  vx: number;
  vy: number;
  alpha: number;
  r: number;
}

interface Firefly {
  x: number;
  y: number;
  vx: number;
  vy: number;
  coreR: number;
  haloR: number;
  alpha: number;
  phase: number;
  pulseSpeed: number;
  driftPhase: number;
  warmth: number; // 0 = pale chartreuse-gold, 1 = warm honey-amber
  bokeh: boolean;
  trail: Array<{ x: number; y: number }>;
}

interface FireflyBurstOrb {
  x: number;
  y: number;
  vx: number;
  vy: number;
  coreR: number;
  haloR: number;
  alpha: number;
  life: number;
  maxLife: number;
  phase: number;
  warmth: number;
  bokeh: boolean;
}

interface FireflyBurstWave {
  x: number;
  y: number;
  r: number;
  maxR: number;
  alpha: number;
  warmth: number;
}

function buildBolt(width: number, height: number): LightningBolt {
  const startX = width * (0.18 + Math.random() * 0.64);
  const points: Array<{ x: number; y: number }> = [{ x: startX, y: 0 }];
  const branches: Array<Array<{ x: number; y: number }>> = [];
  let cx = startX;
  let cy = 0;
  const maxY = height * (0.38 + Math.random() * 0.28);

  while (cy < maxY) {
    cx += (Math.random() - 0.48) * 34;
    cy += 18 + Math.random() * 24;
    points.push({ x: cx, y: cy });

    if (branches.length < 2 && cy > height * 0.1 && Math.random() < 0.28) {
      const bPts: Array<{ x: number; y: number }> = [{ x: cx, y: cy }];
      let bx = cx;
      let by = cy;
      const dir = Math.random() < 0.5 ? -1 : 1;
      for (let k = 0; k < 4; k++) {
        bx += dir * (10 + Math.random() * 18);
        by += 14 + Math.random() * 18;
        bPts.push({ x: bx, y: by });
      }
      branches.push(bPts);
    }
  }

  return { points, branches, alpha: 0.72, flash: 0.11 };
}

function drawSnowCrystal(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  rot: number,
  color: string
) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(rot);
  ctx.strokeStyle = color;
  ctx.lineWidth = Math.max(0.7, r * 0.18);
  ctx.lineCap = "round";

  for (let i = 0; i < 6; i++) {
    ctx.rotate(Math.PI / 3);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(0, -r);
    // Tiny side crystal barbs
    ctx.moveTo(0, -r * 0.58);
    ctx.lineTo(-r * 0.26, -r * 0.78);
    ctx.moveTo(0, -r * 0.58);
    ctx.lineTo(r * 0.26, -r * 0.78);
    ctx.stroke();
  }
  ctx.restore();
}

// Real water bead on glass: round/gently-oval refractive dome (no cartoon teardrop point, no hard border)
function drawGlassBead(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  stretch: number,
  alpha: number,
  isDark: boolean
) {
  if (alpha <= 0.015 || r <= 0.35) return;
  const rx = r;
  const ry = r * (1.0 + Math.min(0.28, stretch * 0.22));
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(1, ry / rx);

  if (isDark) {
    // Soft glassy dome body: faint top, concentrated luminous refracted caustic at bottom belly
    const dome = ctx.createRadialGradient(0, rx * 0.26, rx * 0.08, 0, 0, rx * 1.15);
    dome.addColorStop(0, `rgba(218, 238, 255, ${alpha * 0.34})`);
    dome.addColorStop(0.58, `rgba(186, 218, 250, ${alpha * 0.14})`);
    dome.addColorStop(0.86, `rgba(164, 202, 244, ${alpha * 0.06})`);
    dome.addColorStop(1, "rgba(164, 202, 244, 0)");
    ctx.fillStyle = dome;
    ctx.beginPath();
    ctx.arc(0, 0, rx * 1.15, 0, Math.PI * 2);
    ctx.fill();

    // Soft internal lower caustic crescent (total internal reflection along lower meniscus)
    if (rx >= 1.2) {
      const caust = ctx.createRadialGradient(0, rx * 0.56, 0, 0, rx * 0.45, rx * 0.72);
      caust.addColorStop(0, `rgba(244, 251, 255, ${alpha * 0.62})`);
      caust.addColorStop(0.55, `rgba(210, 234, 255, ${alpha * 0.22})`);
      caust.addColorStop(1, "rgba(210, 234, 255, 0)");
      ctx.fillStyle = caust;
      ctx.beginPath();
      ctx.arc(0, 0, rx * 0.96, 0, Math.PI * 2);
      ctx.fill();
    }

    // Whisper-small off-center specular pinpoint
    const sp = ctx.createRadialGradient(-rx * 0.28, -rx * 0.26, 0, -rx * 0.28, -rx * 0.26, Math.max(0.7, rx * 0.42));
    sp.addColorStop(0, `rgba(255, 255, 255, ${alpha * 0.72})`);
    sp.addColorStop(1, "rgba(255, 255, 255, 0)");
    ctx.fillStyle = sp;
    ctx.beginPath();
    ctx.arc(-rx * 0.28, -rx * 0.26, Math.max(0.7, rx * 0.42), 0, Math.PI * 2);
    ctx.fill();
  } else {
    // Light mode: subtle soft refractive contact shadow below the lower rim
    if (rx >= 1.25) {
      const sh = ctx.createRadialGradient(0.3, rx * 0.48, 0, 0.3, rx * 0.48, rx * 1.4);
      sh.addColorStop(0, `rgba(88, 122, 166, ${alpha * 0.22})`);
      sh.addColorStop(0.55, `rgba(104, 140, 184, ${alpha * 0.08})`);
      sh.addColorStop(1, "rgba(104, 140, 184, 0)");
      ctx.fillStyle = sh;
      ctx.beginPath();
      ctx.arc(0.3, rx * 0.48, rx * 1.4, 0, Math.PI * 2);
      ctx.fill();
    }

    // Clear water dome: subtle cooler sky-tinted upper rim -> luminous white refracted lower belly
    const dome = ctx.createLinearGradient(0, -rx, 0, rx);
    dome.addColorStop(0, `rgba(116, 152, 194, ${alpha * 0.24})`);
    dome.addColorStop(0.45, `rgba(196, 220, 244, ${alpha * 0.14})`);
    dome.addColorStop(1, `rgba(255, 255, 255, ${alpha * 0.74})`);
    ctx.fillStyle = dome;
    ctx.beginPath();
    ctx.arc(0, 0, rx, 0, Math.PI * 2);
    ctx.fill();

    // Soft upper-left pinpoint reflection
    const sp = ctx.createRadialGradient(-rx * 0.28, -rx * 0.26, 0, -rx * 0.28, -rx * 0.26, Math.max(0.65, rx * 0.38));
    sp.addColorStop(0, `rgba(255, 255, 255, ${alpha * 0.92})`);
    sp.addColorStop(1, "rgba(255, 255, 255, 0)");
    ctx.fillStyle = sp;
    ctx.beginPath();
    ctx.arc(-rx * 0.28, -rx * 0.26, Math.max(0.65, rx * 0.38), 0, Math.PI * 2);
    ctx.fill();
  }

  ctx.restore();
}

function createRadialSprite(
  size: number,
  stops: Array<[number, string]>
): HTMLCanvasElement | null {
  if (typeof document === "undefined") return null;
  const c = document.createElement("canvas");
  c.width = size;
  c.height = size;
  const g = c.getContext("2d");
  if (!g) return null;
  const half = size * 0.5;
  const grad = g.createRadialGradient(half, half, 0, half, half, half);
  for (const [offset, color] of stops) {
    grad.addColorStop(offset, color);
  }
  g.fillStyle = grad;
  g.fillRect(0, 0, size, size);
  return c;
}

export function DynamicBackground({
  effect,
  theme,
  paused = false,
}: {
  effect: DynamicBgEffect;
  theme: ResolvedTheme;
  paused?: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const pausedRef = useRef(paused);
  const wakeRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    pausedRef.current = paused;
    if (!paused) {
      wakeRef.current?.();
    }
  }, [paused]);

  useEffect(() => {
    if (effect === "off") return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const reducedMotion =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

    let width = canvas.clientWidth || window.innerWidth;
    let height = canvas.clientHeight || window.innerHeight;
    let currentDpr = Math.min(window.devicePixelRatio || 1, 2);

    const resize = () => {
      const nextW = canvas.clientWidth || window.innerWidth;
      const nextH = canvas.clientHeight || window.innerHeight;
      const nextDpr = Math.min(window.devicePixelRatio || 1, 2);
      if (nextW <= 0 || nextH <= 0) return;
      width = nextW;
      height = nextH;
      currentDpr = nextDpr;
      const targetPixelW = Math.round(width * currentDpr);
      const targetPixelH = Math.round(height * currentDpr);
      if (canvas.width !== targetPixelW || canvas.height !== targetPixelH) {
        canvas.width = targetPixelW;
        canvas.height = targetPixelH;
      }
      ctx.setTransform(currentDpr, 0, 0, currentDpr, 0, 0);
    };
    resize();

    const isDark = theme === "dark";

    // =========================================================================
    // 1. RAINSTORM (3-depth slanted rain streaks + floor ripples + splashes + distant lightning)
    // =========================================================================
    const spawnRainDrop = (initial: boolean): RainDrop => {
      const roll = Math.random();
      const layer: 0 | 1 | 2 = roll < 0.45 ? 0 : roll < 0.84 ? 1 : 2;
      const speedMul = layer === 0 ? 0.72 : layer === 1 ? 1.05 : 1.42;
      const vy = (10.5 + Math.random() * 4.5) * speedMul;
      const vx = -vy * (0.11 + Math.random() * 0.04);
      return {
        x: Math.random() * (width + 180) - 40,
        y: initial ? Math.random() * height : -40 - Math.random() * 140,
        vx,
        vy,
        len:
          layer === 0
            ? 24 + Math.random() * 18
            : layer === 1
              ? 46 + Math.random() * 32
              : 74 + Math.random() * 42,
        width: isDark
          ? layer === 0
            ? 0.75
            : layer === 1
              ? 1.05
              : 1.45
          : layer === 0
            ? 0.7
            : layer === 1
              ? 0.95
              : 1.25,
        alpha:
          layer === 0
            ? isDark
              ? 0.14
              : 0.16
            : layer === 1
              ? isDark
                ? 0.25
                : 0.28
              : isDark
                ? 0.36
                : 0.38,
        layer,
        targetBottomOffset: 5 + Math.random() * 34,
      };
    };

    const rainDrops: RainDrop[] =
      effect === "rain"
        ? Array.from({ length: 82 }, () => spawnRainDrop(true))
        : [];
    const ripples: Ripple[] =
      effect === "rain"
        ? Array.from({ length: 7 }, () => ({
            x: 30 + Math.random() * (width - 60),
            y: height - 8 - Math.random() * 28,
            rx: Math.random() * 12,
            maxRx: 14 + Math.random() * 16,
            alpha: 0.28 + Math.random() * 0.18,
            ring2: Math.random() < 0.6,
          }))
        : [];
    const splashes: SplashDrop[] = [];
    let bolt: LightningBolt | null = null;
    let boltCooldown = 140 + Math.floor(Math.random() * 220);

    // Realistic windowpane rain: fine clinging mist beads + jagged stick-slip runners
    // that leave stationary drying wet rivulets & Plateau-Rayleigh micro-beads on the glass
    const wetTracks: WetTrackSeg[] = [];
    const glassTrailBeads: GlassTrailBead[] = [];

    const spawnGlassDrop = (initial: boolean, isRunner = false): GlassDrop => {
      // Gently favor outer thirds so center code/text remains crisp and breathable
      let x = Math.random() * width;
      if (Math.random() < 0.6) {
        x =
          Math.random() < 0.5
            ? 10 + Math.random() * (width * 0.28)
            : width - 10 - Math.random() * (width * 0.28);
      }
      const r = isRunner ? 1.9 + Math.random() * 1.4 : 0.85 + Math.random() * 1.1;
      const y = initial
        ? isRunner
          ? height * (0.12 + Math.random() * 0.62)
          : height * (0.04 + Math.random() * 0.84)
        : 6 + Math.random() * (height * (isRunner ? 0.28 : 0.72));

      if (initial && isRunner) {
        // Seed a realistic jagged drying wet rivulet fixed on the glass above the runner
        const segs = 14 + Math.floor(Math.random() * 18);
        let cx = x;
        let cy = y;
        let drift = (Math.random() - 0.5) * 0.9;
        for (let k = 0; k < segs; k++) {
          if (Math.random() < 0.26) drift = (Math.random() - 0.5) * 1.6;
          const nx = cx + drift;
          const ny = cy - (3.2 + Math.random() * 3.8);
          if (ny < 4) break;
          const fade = Math.max(0.08, 1 - k / segs);
          wetTracks.push({
            x0: nx,
            y0: ny,
            x1: cx,
            y1: cy,
            w: Math.max(0.55, r * 0.42 * (0.5 + fade * 0.5)),
            alpha: (isDark ? 0.17 : 0.2) * fade,
          });
          if (k > 1 && k % 4 === 0) {
            glassTrailBeads.push({
              x: cx + (Math.random() - 0.5) * 0.6,
              y: cy,
              r: 0.6 + Math.random() * 0.55,
              alpha: (isDark ? 0.46 : 0.52) * fade,
            });
          }
          cx = nx;
          cy = ny;
        }
      }

      return {
        x,
        y,
        r,
        vx: 0,
        vy: isRunner ? 0.9 + Math.random() * 1.4 : 0,
        maxVy: 2.1 + Math.random() * 2.2,
        sliding: isRunner,
        pauseTimer: isRunner ? 0 : 120 + Math.floor(Math.random() * 320),
        burstTimer: isRunner ? 18 + Math.floor(Math.random() * 44) : 0,
        jogTimer: 5 + Math.floor(Math.random() * 14),
        alpha: isDark ? 0.58 + Math.random() * 0.26 : 0.62 + Math.random() * 0.24,
        beadDist: 0,
        lastTrackX: x,
        lastTrackY: y,
      };
    };

    const glassDrops: GlassDrop[] =
      effect === "rain"
        ? Array.from({ length: 34 }, (_, i) => spawnGlassDrop(true, i < 8))
        : [];

    // =========================================================================
    // 2. FIRST SNOW (3-depth bokeh + 6-point crystals + fluffy living snowground)
    // =========================================================================
    const SNOW_COLS = 96;
    const baseBackHeight = (t: number) => {
      const edge = Math.max(0, Math.abs(t - 0.5) * 2 - 0.72) / 0.28;
      const edgeLift = edge * edge * 10;
      return (
        10.5 +
        edgeLift +
        Math.sin(t * Math.PI * 2.4 + 0.5) * 3.0 +
        Math.cos(t * Math.PI * 5.1 - 0.8) * 1.4
      );
    };
    const baseFrontHeight = (t: number) => {
      const edge = Math.max(0, Math.abs(t - 0.5) * 2 - 0.76) / 0.24;
      const edgeLift = edge * edge * 9.5;
      return (
        5.8 +
        edgeLift +
        Math.sin(t * Math.PI * 2.9 + 1.3) * 2.2 +
        Math.cos(t * Math.PI * 6.3 + 0.4) * 1.1
      );
    };

    const extraAccum = new Float32Array(SNOW_COLS);
    if (effect === "snow") {
      for (let c = 0; c < SNOW_COLS; c++) {
        const t = c / (SNOW_COLS - 1);
        extraAccum[c] =
          1.4 +
          Math.sin(t * Math.PI * 4.5 + 0.7) * 0.7 +
          Math.cos(t * Math.PI * 9.0) * 0.35;
      }
    }

    const frontHeightAtT = (t: number) => {
      const clamped = Math.max(0, Math.min(1, t));
      const pos = clamped * (SNOW_COLS - 1);
      const i0 = Math.floor(pos);
      const i1 = Math.min(SNOW_COLS - 1, i0 + 1);
      const frac = pos - i0;
      const accum = extraAccum[i0] * (1 - frac) + extraAccum[i1] * frac;
      return baseFrontHeight(clamped) + accum;
    };

    const frontSurfaceY = (x: number) => height - frontHeightAtT(width > 0 ? x / width : 0);

    const depositSnow = (x: number, amount: number) => {
      if (width <= 0) return;
      const center = Math.round((x / width) * (SNOW_COLS - 1));
      const weights = [0.22, 0.58, 1.0, 0.58, 0.22];
      for (let k = -2; k <= 2; k++) {
        const idx = center + k;
        if (idx >= 0 && idx < SNOW_COLS) {
          extraAccum[idx] = Math.min(4.8, extraAccum[idx] + amount * weights[k + 2]);
        }
      }
    };

    const spawnSnow = (initial: boolean): SnowFlake => {
      const roll = Math.random();
      const layer: 0 | 1 | 2 = roll < 0.42 ? 0 : roll < 0.8 ? 1 : 2;
      const crystal = layer === 2 && Math.random() < 0.48;
      return {
        x: Math.random() * width,
        y: initial ? Math.random() * Math.max(40, height - 16) : -14 - Math.random() * 44,
        vx: -0.16 + Math.random() * 0.44,
        vy:
          layer === 0
            ? 0.36 + Math.random() * 0.34
            : layer === 1
              ? 0.68 + Math.random() * 0.52
              : 1.05 + Math.random() * 0.62,
        r:
          layer === 0
            ? 1.2 + Math.random() * 1.1
            : layer === 1
              ? 2.4 + Math.random() * 1.9
              : crystal
                ? 5.0 + Math.random() * 3.4
                : 4.0 + Math.random() * 3.2,
        alpha:
          layer === 0
            ? isDark
              ? 0.28
              : 0.34
            : layer === 1
              ? isDark
                ? 0.5
                : 0.48
              : isDark
                ? 0.66
                : 0.58,
        phase: Math.random() * Math.PI * 2,
        swayAmp: layer === 0 ? 0.22 : layer === 1 ? 0.48 : 0.72,
        swayFreq: 0.012 + Math.random() * 0.014,
        rot: Math.random() * Math.PI * 2,
        rotSpeed: (Math.random() - 0.5) * 0.018,
        crystal,
        layer,
      };
    };

    const snowFlakes: SnowFlake[] =
      effect === "snow"
        ? Array.from({ length: 76 }, () => spawnSnow(true))
        : [];
    const snowPuffs: SnowPuff[] = [];
    const snowGlints: SnowGlint[] =
      effect === "snow"
        ? Array.from({ length: 28 }, (_, i) => ({
            t: 0.015 + Math.random() * 0.97,
            depthRatio: i < 16 ? Math.random() * 0.26 : 0.22 + Math.random() * 0.62,
            phase: Math.random() * Math.PI * 2,
            speed: 0.026 + Math.random() * 0.044,
            size: i < 10 ? 1.4 + Math.random() * 1.2 : 0.85 + Math.random() * 0.8,
            cross: i < 12,
          }))
        : [];
    const snowGrains: SnowGrain[] =
      effect === "snow"
        ? Array.from({ length: 92 }, (_, i) => ({
            t: (i + Math.random() * 0.85) / 92,
            depthRatio: i < 54 ? Math.random() * 0.28 : 0.25 + Math.random() * 0.7,
            r: i < 54 ? 3.2 + Math.random() * 4.8 : 0.8 + Math.random() * 1.4,
            alpha: i < 54 ? 0.14 + Math.random() * 0.16 : 0.18 + Math.random() * 0.26,
          }))
        : [];

    // =========================================================================
    // 3. METEOR SHOWER (twinkling starfield + 4-point glints + glowing long-tail meteors + sparks)
    // =========================================================================
    const stars: Star[] =
      effect === "meteor"
        ? Array.from({ length: 58 }, (_, i) => ({
            nx: Math.random(),
            ny: Math.random() * 0.88,
            r: i < 8 ? 1.5 + Math.random() * 1.1 : 0.65 + Math.random() * 0.95,
            baseAlpha:
              i < 8
                ? isDark
                  ? 0.65
                  : 0.42
                : isDark
                  ? 0.28 + Math.random() * 0.32
                  : 0.18 + Math.random() * 0.22,
            phase: Math.random() * Math.PI * 2,
            speed: 0.02 + Math.random() * 0.04,
            cross: i < 8,
            hue: isDark
              ? i % 5 === 0
                ? "254, 240, 199"
                : i % 3 === 0
                  ? "186, 230, 253"
                  : "226, 238, 255"
              : i % 5 === 0
                ? "218, 168, 92"
                : i % 3 === 0
                  ? "118, 168, 224"
                  : "140, 154, 212",
          }))
        : [];

    const spawnMeteor = (initialActive: boolean): Meteor => {
      const speed = 7.5 + Math.random() * 5.0;
      const angle = (142 + Math.random() * 12) * (Math.PI / 180);
      const startX = width * (0.28 + Math.random() * 0.82);
      const startY = -10 + Math.random() * (height * 0.34);
      const maxLife = 44 + Math.floor(Math.random() * 34);
      return {
        x: initialActive ? width * (0.45 + Math.random() * 0.45) : startX,
        y: initialActive ? height * (0.1 + Math.random() * 0.35) : startY,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        len: 130 + Math.random() * 95,
        alpha: 0.9,
        life: initialActive ? Math.floor(maxLife * 0.25) : 0,
        maxLife: maxLife + 16,
        cooldown: initialActive ? 0 : 12 + Math.floor(Math.random() * 52),
        width: 1.5 + Math.random() * 0.9,
        warm: Math.random() < 0.25,
      };
    };

    const meteors: Meteor[] =
      effect === "meteor"
        ? Array.from({ length: 5 }, (_, i) => spawnMeteor(i < 2))
        : [];
    const meteorSparks: Spark[] = [];

    // =========================================================================
    // 4. FIREFLIES (layered luminous bokeh orbs + bright core + dreamy 3-tone light bokeh)
    // =========================================================================
    const fireflies: Firefly[] =
      effect === "firefly"
        ? Array.from({ length: 34 }, (_, i) => {
            const bokeh = i < 12;
            return {
              x: Math.random() * width,
              y: Math.random() * height,
              vx: (Math.random() - 0.5) * (bokeh ? 0.28 : 0.58),
              vy: -0.08 + (Math.random() - 0.5) * (bokeh ? 0.24 : 0.45),
              coreR: bokeh
                ? 3.2 + Math.random() * 3.5
                : isDark
                  ? 1.7 + Math.random() * 1.9
                  : 1.5 + Math.random() * 1.6,
              haloR: bokeh
                ? isDark
                  ? 20 + Math.random() * 20
                  : 24 + Math.random() * 22
                : isDark
                  ? 11 + Math.random() * 12
                  : 15 + Math.random() * 14,
              alpha: bokeh
                ? isDark
                  ? 0.28 + Math.random() * 0.22
                  : 0.32 + Math.random() * 0.18
                : isDark
                  ? 0.68 + Math.random() * 0.28
                  : 0.58 + Math.random() * 0.24,
              phase: Math.random() * Math.PI * 2,
              pulseSpeed: 0.018 + Math.random() * 0.028,
              driftPhase: Math.random() * Math.PI * 2,
              warmth: Math.random(),
              bokeh,
              trail: [],
            };
          })
        : [];
    const burstOrbs: FireflyBurstOrb[] = [];
    const burstWaves: FireflyBurstWave[] = [];
    let burstCooldown = 42; // First luminous divider burst ~0.7s in, then every ~4.5-6.5s
    let seamCharge = 0; // 0..1 charging phase on the glowing sidebar divider seam
    let seamFlash = 0; // post-burst afterglow on the divider seam
    let cachedAnchorX = width * 0.38;
    let cachedHasDivider = false;

    const refreshFireflyAnchor = () => {
      const sep = canvas.parentElement?.querySelector('[role="separator"]');
      if (sep) {
        const cRect = canvas.getBoundingClientRect();
        const sRect = sep.getBoundingClientRect();
        if (sRect.width > 0 && cRect.width > 0) {
          cachedAnchorX = sRect.left - cRect.left + sRect.width * 0.5;
          cachedHasDivider = true;
          return;
        }
      }
      cachedAnchorX = width * 0.14;
      cachedHasDivider = false;
    };
    if (effect === "firefly") {
      refreshFireflyAnchor();
    }

    const triggerFireflyBurst = (cx: number, cy: number, baseWarmth: number) => {
      seamFlash = 1;
      // Grand expanding luminous ring that grows outward as fireflies bloom and fades smoothly
      burstWaves.push({
        x: cx,
        y: cy,
        r: 12,
        maxR: Math.min(310, Math.max(210, width * 0.29)),
        alpha: isDark ? 0.62 : 0.44,
        warmth: baseWarmth,
      });

      // Release a lush cluster of 26-32 mixed bokeh & pinpoint fireflies from the divider rift
      const count = 26 + Math.floor(Math.random() * 7);
      for (let k = 0; k < count; k++) {
        if (burstOrbs.length >= 120) break;
        const angle = (Math.PI * 2 * k) / count + (Math.random() - 0.5) * 0.38;
        const speed = 0.75 + Math.random() * 2.55;
        const bokeh = k % 3 !== 2; // Rich dreamy bokeh ratio matching reference burst cloud
        burstOrbs.push({
          x: cx + Math.cos(angle) * (3 + Math.random() * 8),
          y: cy + Math.sin(angle) * (3 + Math.random() * 8),
          vx: Math.cos(angle) * speed + (cachedHasDivider ? 0.22 : 0),
          vy: Math.sin(angle) * speed - 0.18,
          coreR: bokeh ? 2.4 + Math.random() * 2.6 : 1.15 + Math.random() * 1.45,
          haloR: bokeh
            ? isDark
              ? 18 + Math.random() * 22
              : 20 + Math.random() * 20
            : isDark
              ? 9 + Math.random() * 11
              : 11 + Math.random() * 12,
          alpha: bokeh
            ? isDark
              ? 0.4 + Math.random() * 0.26
              : 0.34 + Math.random() * 0.18
            : isDark
              ? 0.82 + Math.random() * 0.18
              : 0.68 + Math.random() * 0.2,
          life: 0,
          maxLife: 155 + Math.floor(Math.random() * 105),
          phase: Math.random() * Math.PI * 2,
          warmth: Math.max(0, Math.min(1, baseWarmth + (Math.random() - 0.5) * 0.4)),
          bokeh,
        });
      }
    };

    // Pre-baked offscreen radial glow sprites (eliminates 60--190 createRadialGradient
    // allocations per animation frame while preserving identical soft optical falloff).
    const snowFlakeSprite =
      effect === "snow"
        ? createRadialSprite(
            48,
            isDark
              ? [
                  [0, "rgba(236, 245, 255, 1)"],
                  [0.55, "rgba(236, 245, 255, 0.55)"],
                  [1, "rgba(236, 245, 255, 0)"],
                ]
              : [
                  [0, "rgba(255, 255, 255, 1)"],
                  [0.45, "rgba(136, 174, 222, 0.55)"],
                  [1, "rgba(136, 174, 222, 0)"],
                ]
          )
        : null;
    const snowPillowSprite =
      effect === "snow"
        ? createRadialSprite(
            48,
            isDark
              ? [
                  [0, "rgba(248, 252, 255, 1)"],
                  [0.55, "rgba(222, 240, 255, 0.48)"],
                  [1, "rgba(222, 240, 255, 0)"],
                ]
              : [
                  [0, "rgba(255, 255, 255, 1)"],
                  [0.6, "rgba(176, 206, 240, 0.42)"],
                  [1, "rgba(176, 206, 240, 0)"],
                ]
          )
        : null;
    const snowSparkleSprite =
      effect === "snow"
        ? createRadialSprite(
            48,
            [
              [0, "rgba(255, 255, 255, 1)"],
              [0.45, isDark ? "rgba(204, 232, 255, 0.55)" : "rgba(128, 172, 226, 0.55)"],
              [1, "rgba(204, 232, 255, 0)"],
            ]
          )
        : null;
    const snowMistSprite =
      effect === "snow"
        ? createRadialSprite(
            48,
            [
              [0, isDark ? "rgba(242, 249, 255, 1)" : "rgba(130, 168, 214, 0.85)"],
              [1, "rgba(242, 249, 255, 0)"],
            ]
          )
        : null;

    const starSprites = new Map<string, HTMLCanvasElement>();
    if (effect === "meteor") {
      for (const s of stars) {
        if (!starSprites.has(s.hue)) {
          const sp = createRadialSprite(32, [
            [0, `rgba(${s.hue}, 1)`],
            [1, `rgba(${s.hue}, 0)`],
          ]);
          if (sp) starSprites.set(s.hue, sp);
        }
      }
    }

    const fireflySprites: Record<string, HTMLCanvasElement | null> = {};
    if (effect === "firefly") {
      if (isDark) {
        fireflySprites["dark-warm-bokeh"] = createRadialSprite(64, [
          [0, "rgba(255, 253, 232, 0.58)"],
          [0.2, "rgba(250, 232, 152, 0.42)"],
          [0.55, "rgba(226, 212, 128, 0.16)"],
          [1, "rgba(226, 212, 128, 0)"],
        ]);
        fireflySprites["dark-warm-sharp"] = createRadialSprite(64, [
          [0, "rgba(255, 253, 232, 1)"],
          [0.2, "rgba(250, 232, 152, 0.68)"],
          [0.55, "rgba(226, 212, 128, 0.22)"],
          [1, "rgba(226, 212, 128, 0)"],
        ]);
        fireflySprites["dark-cool-bokeh"] = createRadialSprite(64, [
          [0, "rgba(255, 253, 232, 0.58)"],
          [0.2, "rgba(232, 248, 178, 0.42)"],
          [0.55, "rgba(202, 232, 148, 0.16)"],
          [1, "rgba(202, 232, 148, 0)"],
        ]);
        fireflySprites["dark-cool-sharp"] = createRadialSprite(64, [
          [0, "rgba(255, 253, 232, 1)"],
          [0.2, "rgba(232, 248, 178, 0.68)"],
          [0.55, "rgba(202, 232, 148, 0.22)"],
          [1, "rgba(202, 232, 148, 0)"],
        ]);
      } else {
        const palettes = [
          { key: "p0", core: "154, 198, 72", mid: "184, 220, 114", outer: "198, 230, 140" },
          { key: "p1", core: "228, 162, 86", mid: "242, 194, 134", outer: "246, 210, 162" },
          { key: "p2", core: "108, 176, 220", mid: "148, 204, 236", outer: "178, 220, 244" },
        ];
        for (const p of palettes) {
          fireflySprites[`light-${p.key}-bokeh`] = createRadialSprite(64, [
            [0, `rgba(${p.core}, 0.26)`],
            [0.25, `rgba(${p.mid}, 0.22)`],
            [0.62, `rgba(${p.outer}, 0.11)`],
            [1, `rgba(${p.outer}, 0)`],
          ]);
          fireflySprites[`light-${p.key}-sharp`] = createRadialSprite(64, [
            [0, `rgba(${p.core}, 0.52)`],
            [0.25, `rgba(${p.mid}, 0.34)`],
            [0.62, `rgba(${p.outer}, 0.14)`],
            [1, `rgba(${p.outer}, 0)`],
          ]);
        }
      }
    }

    let frameId = 0;
    let tick = 0;

    const renderFrame = () => {
      if (document.hidden || pausedRef.current) {
        frameId = 0;
        return;
      }
      const liveW = canvas.clientWidth || window.innerWidth;
      const liveH = canvas.clientHeight || window.innerHeight;
      const liveDpr = Math.min(window.devicePixelRatio || 1, 2);
      if (
        liveW > 0 &&
        liveH > 0 &&
        (liveW !== width ||
          liveH !== height ||
          liveDpr !== currentDpr ||
          canvas.width !== Math.round(liveW * liveDpr) ||
          canvas.height !== Math.round(liveH * liveDpr))
      ) {
        resize();
      }

      tick += 1;
      // Always reset to identity to clear 100% of the physical backing store,
      // then re-apply DPR scale so WebView2/Chromium GPU context resets can never
      // leave un-cleared strips or shrink drawing to 1/dpr.
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.setTransform(currentDpr, 0, 0, currentDpr, 0, 0);

      if (effect === "rain") {
        // Distant lightning flash & delicate forked bolt
        if (!reducedMotion) {
          if (bolt) {
            bolt.alpha *= 0.84;
            bolt.flash *= 0.8;
            if (bolt.alpha < 0.02) bolt = null;
          } else {
            boltCooldown -= 1;
            if (boltCooldown <= 0) {
              bolt = buildBolt(width, height);
              boltCooldown = 200 + Math.floor(Math.random() * 320);
            }
          }
        }

        if (bolt) {
          // Soft ambient storm cloud glow
          const glow = ctx.createRadialGradient(
            bolt.points[0].x,
            0,
            10,
            bolt.points[0].x,
            height * 0.25,
            width * 0.65
          );
          glow.addColorStop(
            0,
            isDark
              ? `rgba(186, 220, 255, ${bolt.flash})`
              : `rgba(148, 184, 228, ${bolt.flash * 0.65})`
          );
          glow.addColorStop(1, "rgba(186, 220, 255, 0)");
          ctx.fillStyle = glow;
          ctx.fillRect(0, 0, width, height);

          // Main bolt + branches
          const drawChain = (pts: Array<{ x: number; y: number }>, lw: number, a: number) => {
            if (pts.length < 2) return;
            ctx.beginPath();
            ctx.moveTo(pts[0].x, pts[0].y);
            for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i].x, pts[i].y);
            ctx.strokeStyle = isDark
              ? `rgba(219, 238, 255, ${a})`
              : `rgba(118, 158, 212, ${a * 0.72})`;
            ctx.lineWidth = lw;
            ctx.lineJoin = "round";
            ctx.stroke();
          };
          drawChain(bolt.points, 3.2, bolt.alpha * 0.22);
          drawChain(bolt.points, 1.2, bolt.alpha * 0.85);
          for (const br of bolt.branches) {
            drawChain(br, 0.8, bolt.alpha * 0.5);
          }
        }

        // Slanted gradient rain streaks
        ctx.lineCap = "round";
        for (let i = 0; i < rainDrops.length; i++) {
          const d = rainDrops[i];
          const norm = Math.hypot(d.vx, d.vy) || 1;
          const tailX = d.x - (d.vx / norm) * d.len;
          const tailY = d.y - (d.vy / norm) * d.len;

          const grad = ctx.createLinearGradient(tailX, tailY, d.x, d.y);
          const rgb = isDark ? "196, 220, 255" : "126, 160, 200";
          grad.addColorStop(0, `rgba(${rgb}, 0)`);
          grad.addColorStop(0.65, `rgba(${rgb}, ${d.alpha * 0.6})`);
          grad.addColorStop(1, `rgba(${rgb}, ${d.alpha})`);

          ctx.strokeStyle = grad;
          ctx.lineWidth = d.width;
          ctx.beginPath();
          ctx.moveTo(tailX, tailY);
          ctx.lineTo(d.x, d.y);
          ctx.stroke();

          if (!reducedMotion) {
            d.x += d.vx;
            d.y += d.vy;
            const targetY = height - d.targetBottomOffset;
            if (d.y >= targetY) {
              // Spawn realistic water ripple & micro-splash near the bottom surface
              if (d.layer >= 1 && ripples.length < 18 && d.x > 16 && d.x < width - 16) {
                ripples.push({
                  x: d.x,
                  y: targetY,
                  rx: 2,
                  maxRx: d.layer === 2 ? 18 + Math.random() * 14 : 11 + Math.random() * 10,
                  alpha: isDark ? 0.34 : 0.34,
                  ring2: d.layer === 2,
                });
                if (splashes.length < 24) {
                  for (let s = 0; s < 2; s++) {
                    splashes.push({
                      x: d.x,
                      y: targetY,
                      vx: (s === 0 ? -1 : 1) * (0.7 + Math.random() * 1.2),
                      vy: -(1.4 + Math.random() * 1.6),
                      alpha: isDark ? 0.42 : 0.34,
                      r: 0.9 + Math.random() * 0.6,
                    });
                  }
                }
              }
              rainDrops[i] = spawnRainDrop(false);
            }
          }
        }

        // Bottom surface concentric rain ripples
        const ripRgb = isDark ? "186, 216, 252" : "118, 154, 198";
        for (let i = ripples.length - 1; i >= 0; i--) {
          const rp = ripples[i];
          const progress = rp.rx / rp.maxRx;
          const a = rp.alpha * (1 - progress);
          if (a > 0.01) {
            ctx.strokeStyle = `rgba(${ripRgb}, ${a})`;
            ctx.lineWidth = 0.9;
            ctx.beginPath();
            ctx.ellipse(rp.x, rp.y, rp.rx, rp.rx * 0.26, 0, 0, Math.PI * 2);
            ctx.stroke();

            if (rp.ring2 && rp.rx > 5) {
              ctx.strokeStyle = `rgba(${ripRgb}, ${a * 0.55})`;
              ctx.lineWidth = 0.7;
              ctx.beginPath();
              ctx.ellipse(
                rp.x,
                rp.y,
                rp.rx * 0.55,
                rp.rx * 0.55 * 0.26,
                0,
                0,
                Math.PI * 2
              );
              ctx.stroke();
            }
          }
          if (!reducedMotion) {
            rp.rx += 0.58;
            if (rp.rx >= rp.maxRx) ripples.splice(i, 1);
          }
        }

        // Micro splash droplets
        for (let i = splashes.length - 1; i >= 0; i--) {
          const sp = splashes[i];
          ctx.fillStyle = `rgba(${ripRgb}, ${sp.alpha})`;
          ctx.beginPath();
          ctx.arc(sp.x, sp.y, sp.r, 0, Math.PI * 2);
          ctx.fill();
          if (!reducedMotion) {
            sp.x += sp.vx;
            sp.y += sp.vy;
            sp.vy += 0.22;
            sp.alpha -= 0.032;
            if (sp.alpha <= 0.01) splashes.splice(i, 1);
          }
        }

        // Stationary drying wet rivulets left fixed on the windowpane
        const trackRgb = isDark ? "198, 224, 252" : "116, 152, 194";
        ctx.lineCap = "round";
        for (let i = wetTracks.length - 1; i >= 0; i--) {
          const seg = wetTracks[i];
          ctx.strokeStyle = `rgba(${trackRgb}, ${seg.alpha})`;
          ctx.lineWidth = seg.w;
          ctx.beginPath();
          ctx.moveTo(seg.x0, seg.y0);
          ctx.lineTo(seg.x1, seg.y1);
          ctx.stroke();

          if (!reducedMotion) {
            seg.alpha -= 0.0011;
            if (seg.alpha <= 0.008) wetTracks.splice(i, 1);
          }
        }

        // Residual Plateau-Rayleigh micro-beads drying along old wet tracks
        for (let i = glassTrailBeads.length - 1; i >= 0; i--) {
          const b = glassTrailBeads[i];
          drawGlassBead(ctx, b.x, b.y, b.r, 0, b.alpha, isDark);
          if (!reducedMotion) {
            b.alpha -= 0.0015;
            if (b.alpha <= 0.02) glassTrailBeads.splice(i, 1);
          }
        }

        // Glass water beads: clinging condensation + jagged stick-slip gravity runners
        for (let i = 0; i < glassDrops.length; i++) {
          const gd = glassDrops[i];
          const stretch = gd.sliding && gd.pauseTimer <= 0 ? Math.min(1, gd.vy * 0.25) : 0;
          const bottomFade = gd.y > height - 24 ? Math.max(0, (height - gd.y) / 24) : 1;
          drawGlassBead(ctx, gd.x, gd.y, gd.r, stretch, gd.alpha * bottomFade, isDark);

          if (!reducedMotion) {
            if (!gd.sliding) {
              // Fine condensation bead gathers moisture slowly until critical mass
              gd.r = Math.min(2.4, gd.r + 0.0009);
              gd.pauseTimer -= 1;
              if (gd.pauseTimer <= 0 && gd.r >= 1.85) {
                gd.sliding = true;
                gd.vy = 0.65 + Math.random() * 1.0;
                gd.burstTimer = 16 + Math.floor(Math.random() * 38);
                gd.lastTrackX = gd.x;
                gd.lastTrackY = gd.y;
              }
            } else if (gd.pauseTimer > 0) {
              // Sudden friction halt on dry hydrophobic spot
              gd.vy *= 0.68;
              gd.vx *= 0.65;
              gd.pauseTimer -= 1;
              if (gd.pauseTimer <= 0) {
                gd.vy = 0.8 + Math.random() * 1.4;
                gd.burstTimer = 14 + Math.floor(Math.random() * 40);
                gd.lastTrackX = gd.x;
                gd.lastTrackY = gd.y;
              }
            } else {
              // Sharp organic jagged rivulet trickle (micro-imperfection lateral jogs)
              gd.vy = Math.min(gd.maxVy, gd.vy + 0.075 * (gd.r / 2.2));
              gd.jogTimer -= 1;
              if (gd.jogTimer <= 0) {
                gd.jogTimer = 4 + Math.floor(Math.random() * 11);
                gd.vx = (Math.random() - 0.5) * (0.65 + Math.random() * 0.9);
              }
              gd.vx *= 0.9;
              gd.x += gd.vx;
              gd.y += gd.vy;
              gd.beadDist += gd.vy;
              gd.burstTimer -= 1;

              // Leave a stationary wet track segment fixed onto the glass
              if (Math.hypot(gd.x - gd.lastTrackX, gd.y - gd.lastTrackY) >= 3.2) {
                if (wetTracks.length < 320) {
                  wetTracks.push({
                    x0: gd.lastTrackX,
                    y0: gd.lastTrackY,
                    x1: gd.x,
                    y1: gd.y,
                    w: Math.max(0.55, gd.r * 0.42),
                    alpha: isDark ? 0.16 : 0.2,
                  });
                }
                gd.lastTrackX = gd.x;
                gd.lastTrackY = gd.y;
              }

              // Shed micro-bead & tiny mass loss as thin water film breaks up
              if (gd.beadDist >= 16 + Math.random() * 20) {
                gd.beadDist = 0;
                gd.r = Math.max(1.55, gd.r - 0.03);
                if (glassTrailBeads.length < 75 && gd.y > 10 && gd.y < height - 18) {
                  glassTrailBeads.push({
                    x: gd.x + (Math.random() - 0.5) * 0.7,
                    y: gd.y - gd.r * 0.9,
                    r: 0.55 + Math.random() * 0.55,
                    alpha: gd.alpha * 0.72,
                  });
                }
              }

              // Abrupt stick-slip pause after a trickle burst (smaller drops stall more often)
              if (gd.burstTimer <= 0 && Math.random() < (gd.r < 2.7 ? 0.75 : 0.45)) {
                gd.pauseTimer = 24 + Math.floor(Math.random() * 75);
              }

              // Coalesce with smaller clinging beads in path -> realistic mass & speed surge
              for (let j = 0; j < glassDrops.length; j++) {
                if (j === i) continue;
                const other = glassDrops[j];
                if (other.r >= gd.r) continue;
                const dist = Math.hypot(gd.x - other.x, gd.y - other.y);
                if (dist < gd.r + other.r + 2.2) {
                  gd.r = Math.min(3.7, Math.hypot(gd.r, other.r * 0.55));
                  gd.vy = Math.min(gd.maxVy * 1.3, gd.vy + 0.85);
                  gd.burstTimer += 16;
                  gd.pauseTimer = 0;
                  glassDrops[j] = spawnGlassDrop(false, false);
                }
              }
            }

            if (gd.y > height + 8 || gd.x < -12 || gd.x > width + 12) {
              glassDrops[i] = spawnGlassDrop(false, i < 8);
            }
          }
        }
      } else if (effect === "snow") {
        const snowRgb = isDark ? "236, 245, 255" : "116, 156, 208";
        const windGust = Math.sin(tick * 0.0085) * 0.28 + Math.sin(tick * 0.021) * 0.09;

        // Smooth natural angle-of-repose relaxation so drifts stay velvety & never bury controls
        if (!reducedMotion && tick % 6 === 0) {
          for (let c = 1; c < SNOW_COLS - 1; c++) {
            const avg = (extraAccum[c - 1] + extraAccum[c] * 2 + extraAccum[c + 1]) * 0.25;
            extraAccum[c] = Math.max(0.8, avg * 0.9985);
          }
        }

        const drawFlake = (f: SnowFlake) => {
          const groundY = frontSurfaceY(f.x);
          const nearGround = f.layer === 0 && f.y > groundY - 10;
          const a = nearGround
            ? f.alpha * Math.max(0, (groundY - f.y + 4) / 14)
            : f.alpha;
          if (a <= 0.01) return;

          if (f.crystal) {
            drawSnowCrystal(ctx, f.x, f.y, f.r, f.rot, `rgba(${snowRgb}, ${a * 0.9})`);
          } else if (snowFlakeSprite) {
            ctx.globalAlpha = Math.min(1, a);
            ctx.drawImage(snowFlakeSprite, f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
            ctx.globalAlpha = 1;
          } else {
            const grad = ctx.createRadialGradient(f.x, f.y, 0, f.x, f.y, f.r);
            if (isDark) {
              grad.addColorStop(0, `rgba(${snowRgb}, ${a})`);
              grad.addColorStop(0.55, `rgba(${snowRgb}, ${a * 0.55})`);
              grad.addColorStop(1, `rgba(${snowRgb}, 0)`);
            } else {
              grad.addColorStop(0, `rgba(255, 255, 255, ${Math.min(0.95, a * 1.1)})`);
              grad.addColorStop(0.45, `rgba(136, 174, 222, ${a * 0.55})`);
              grad.addColorStop(1, "rgba(136, 174, 222, 0)");
            }
            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
            ctx.fill();
          }
        };

        const traceDriftPath = (getY: (t: number) => number, closeBottom: boolean) => {
          const step = width / (SNOW_COLS - 1);
          ctx.beginPath();
          let prevX = 0;
          let prevY = getY(0);
          ctx.moveTo(prevX, prevY);
          for (let c = 1; c < SNOW_COLS; c++) {
            const x = c * step;
            const y = getY(c / (SNOW_COLS - 1));
            const mx = (prevX + x) * 0.5;
            const my = (prevY + y) * 0.5;
            ctx.quadraticCurveTo(prevX, prevY, mx, my);
            prevX = x;
            prevY = y;
          }
          ctx.lineTo(width, prevY);
          if (closeBottom) {
            ctx.lineTo(width, height + 2);
            ctx.lineTo(0, height + 2);
            ctx.closePath();
          }
        };

        // 1. Far background flakes behind snow hills
        for (const f of snowFlakes) {
          if (f.layer === 0) drawFlake(f);
        }

        // 2. Soft low-lying winter frost mist along bottom floor
        const frostHaze = ctx.createLinearGradient(0, height - 38, 0, height);
        if (isDark) {
          frostHaze.addColorStop(0, "rgba(196, 224, 255, 0)");
          frostHaze.addColorStop(0.55, "rgba(196, 224, 255, 0.04)");
          frostHaze.addColorStop(1, "rgba(218, 238, 255, 0.14)");
        } else {
          frostHaze.addColorStop(0, "rgba(194, 218, 246, 0)");
          frostHaze.addColorStop(0.65, "rgba(194, 218, 246, 0.12)");
          frostHaze.addColorStop(1, "rgba(182, 210, 242, 0.24)");
        }
        ctx.fillStyle = frostHaze;
        ctx.fillRect(0, height - 38, width, 38);

        // 3. Far soft snowdrift silhouette (远景雪坡，无生硬描边)
        traceDriftPath((t) => height - baseBackHeight(t), true);
        const backGrad = ctx.createLinearGradient(0, height - 26, 0, height);
        if (isDark) {
          backGrad.addColorStop(0, "rgba(210, 232, 255, 0.14)");
          backGrad.addColorStop(0.65, "rgba(176, 208, 244, 0.09)");
          backGrad.addColorStop(1, "rgba(154, 188, 230, 0.05)");
        } else {
          backGrad.addColorStop(0, "rgba(174, 202, 236, 0.24)");
          backGrad.addColorStop(0.5, "rgba(222, 236, 252, 0.22)");
          backGrad.addColorStop(1, "rgba(238, 246, 255, 0.28)");
        }
        ctx.fillStyle = backGrad;
        ctx.fill();

        // 4. Mid-layer snowflakes drifting between far hill and front snowbank
        for (const f of snowFlakes) {
          if (f.layer === 1) drawFlake(f);
        }

        // 5. Front fluffy living snowground (前景蓬松积雪地)
        traceDriftPath((t) => height - frontHeightAtT(t), true);
        const frontGrad = ctx.createLinearGradient(0, height - 22, 0, height);
        if (isDark) {
          frontGrad.addColorStop(0, "rgba(236, 247, 255, 0.34)");
          frontGrad.addColorStop(0.4, "rgba(212, 234, 255, 0.28)");
          frontGrad.addColorStop(1, "rgba(186, 216, 248, 0.22)");
        } else {
          frontGrad.addColorStop(0, "rgba(164, 196, 234, 0.34)");
          frontGrad.addColorStop(0.28, "rgba(238, 246, 255, 0.44)");
          frontGrad.addColorStop(1, "rgba(255, 255, 255, 0.54)");
        }
        ctx.fillStyle = frontGrad;
        ctx.fill();

        // Fluffy radial snow-pillows along the crest + fine powder micro-grains (真实蓬松积雪质感)
        for (let idx = 0; idx < snowGrains.length; idx++) {
          const g = snowGrains[idx];
          const h = frontHeightAtT(g.t);
          const gx = g.t * width;
          const gy = height - h + g.depthRatio * h;
          if (idx < 54) {
            if (snowPillowSprite) {
              ctx.globalAlpha = Math.min(1, g.alpha * (isDark ? 1.15 : 1.35));
              ctx.drawImage(snowPillowSprite, gx - g.r, gy - g.r, g.r * 2, g.r * 2);
              ctx.globalAlpha = 1;
            } else {
              const pillow = ctx.createRadialGradient(gx, gy, 0, gx, gy, g.r);
              if (isDark) {
                pillow.addColorStop(0, `rgba(248, 252, 255, ${g.alpha * 1.15})`);
                pillow.addColorStop(0.55, `rgba(222, 240, 255, ${g.alpha * 0.55})`);
                pillow.addColorStop(1, "rgba(222, 240, 255, 0)");
              } else {
                pillow.addColorStop(0, `rgba(255, 255, 255, ${g.alpha * 1.4})`);
                pillow.addColorStop(0.6, `rgba(176, 206, 240, ${g.alpha * 0.55})`);
                pillow.addColorStop(1, "rgba(176, 206, 240, 0)");
              }
              ctx.fillStyle = pillow;
              ctx.beginPath();
              ctx.arc(gx, gy, g.r, 0, Math.PI * 2);
              ctx.fill();
            }
          } else {
            ctx.fillStyle = isDark
              ? `rgba(250, 253, 255, ${g.alpha})`
              : `rgba(148, 184, 226, ${g.alpha * 0.9})`;
            ctx.beginPath();
            ctx.arc(gx, gy, g.r, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        // Soft feathery frost bloom hugging the snow crest (no harsh wire outline)
        traceDriftPath((t) => height - frontHeightAtT(t), false);
        ctx.strokeStyle = isDark
          ? "rgba(232, 246, 255, 0.28)"
          : "rgba(164, 198, 236, 0.24)";
        ctx.lineWidth = 4.2;
        ctx.stroke();

        // Twinkling ice-crystal sparkles resting on the snow crust (雪面碎冰反光)
        for (const gl of snowGlints) {
          const twinkle = 0.5 + 0.5 * Math.sin(tick * gl.speed + gl.phase);
          if (twinkle < 0.35) continue;
          const intensity = (twinkle - 0.35) / 0.65;
          const h = frontHeightAtT(gl.t);
          const gx = gl.t * width;
          const gy = height - h + gl.depthRatio * Math.max(3, h * 0.72);
          const a = intensity * (isDark ? 0.85 : 0.72);

          const sr = gl.size * 2.6;
          if (snowSparkleSprite) {
            ctx.globalAlpha = Math.min(1, a);
            ctx.drawImage(snowSparkleSprite, gx - sr, gy - sr, sr * 2, sr * 2);
            ctx.globalAlpha = 1;
          } else {
            const sparkle = ctx.createRadialGradient(gx, gy, 0, gx, gy, sr);
            sparkle.addColorStop(0, `rgba(255, 255, 255, ${a})`);
            sparkle.addColorStop(
              0.45,
              isDark ? `rgba(204, 232, 255, ${a * 0.55})` : `rgba(128, 172, 226, ${a * 0.55})`
            );
            sparkle.addColorStop(1, "rgba(204, 232, 255, 0)");
            ctx.fillStyle = sparkle;
            ctx.beginPath();
            ctx.arc(gx, gy, sr, 0, Math.PI * 2);
            ctx.fill();
          }

          if (gl.cross && intensity > 0.45) {
            const arm = gl.size * (1.8 + intensity * 1.4);
            ctx.strokeStyle = isDark
              ? `rgba(246, 252, 255, ${a * 0.75})`
              : `rgba(104, 152, 214, ${a * 0.65})`;
            ctx.lineWidth = 0.75;
            ctx.beginPath();
            ctx.moveTo(gx - arm, gy);
            ctx.lineTo(gx + arm, gy);
            ctx.moveTo(gx, gy - arm);
            ctx.lineTo(gx, gy + arm);
            ctx.stroke();
          }
        }

        // 6. Foreground crystalline flakes + landing powder puffs
        for (const f of snowFlakes) {
          if (f.layer === 2) drawFlake(f);
        }

        for (let i = snowPuffs.length - 1; i >= 0; i--) {
          const p = snowPuffs[i];
          if (p.mist) {
            if (snowMistSprite) {
              ctx.globalAlpha = Math.max(0, Math.min(1, p.alpha));
              ctx.drawImage(snowMistSprite, p.x - p.r, p.y - p.r, p.r * 2, p.r * 2);
              ctx.globalAlpha = 1;
            } else {
              const g = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.r);
              g.addColorStop(
                0,
                isDark ? `rgba(242, 249, 255, ${p.alpha})` : `rgba(130, 168, 214, ${p.alpha * 0.85})`
              );
              g.addColorStop(1, "rgba(242, 249, 255, 0)");
              ctx.fillStyle = g;
              ctx.beginPath();
              ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
              ctx.fill();
            }
            if (!reducedMotion) {
              p.r += (p.maxR - p.r) * 0.14;
              p.y -= 0.08;
              p.alpha -= 0.018;
            }
          } else {
            ctx.fillStyle = isDark
              ? `rgba(244, 250, 255, ${p.alpha})`
              : `rgba(96, 142, 198, ${p.alpha})`;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
            ctx.fill();
            if (!reducedMotion) {
              p.x += p.vx;
              p.y += p.vy;
              p.vy += 0.09;
              p.alpha -= 0.025;
            }
          }
          if (p.alpha <= 0.01) snowPuffs.splice(i, 1);
        }

        // Advance all snowflakes and let them settle physically onto the snowbank
        if (!reducedMotion) {
          for (let i = 0; i < snowFlakes.length; i++) {
            const f = snowFlakes[i];
            f.x +=
              f.vx +
              windGust * (f.layer === 0 ? 0.55 : f.layer === 1 ? 0.85 : 1.15) +
              Math.sin(tick * f.swayFreq + f.phase) * f.swayAmp;
            f.y += f.vy;
            f.rot += f.rotSpeed;

            const groundY = frontSurfaceY(f.x);
            if (f.y >= groundY + (f.layer === 0 ? 4 : 0)) {
              // Physically accumulate powder on the snowdrift & emit soft landing puff
              if (f.layer >= 1) {
                depositSnow(f.x, f.layer === 2 ? 0.22 : 0.11);
                if (snowPuffs.length < 32 && f.x > 8 && f.x < width - 8) {
                  snowPuffs.push({
                    x: f.x,
                    y: groundY + 1,
                    vx: 0,
                    vy: 0,
                    r: 2.2,
                    maxR: f.layer === 2 ? 10.5 : 6.5,
                    alpha: isDark ? 0.36 : 0.3,
                    mist: true,
                  });
                  if (f.layer === 2) {
                    for (let s = 0; s < 2; s++) {
                      snowPuffs.push({
                        x: f.x,
                        y: groundY,
                        vx: (s === 0 ? -1 : 1) * (0.35 + Math.random() * 0.55),
                        vy: -(0.65 + Math.random() * 0.75),
                        r: 1.0 + Math.random() * 0.7,
                        maxR: 1.6,
                        alpha: isDark ? 0.58 : 0.46,
                        mist: false,
                      });
                    }
                  }
                }
              }
              snowFlakes[i] = spawnSnow(false);
            }
            if (f.x < -16) f.x = width + 16;
            if (f.x > width + 16) f.x = -16;
          }
        }
      } else if (effect === "meteor") {
        // Twinkling starfield + 4-point star glints (normalized to viewport on resize)
        for (const s of stars) {
          const sx = s.nx * width;
          const sy = s.ny * height;
          const twinkle = 0.55 + 0.45 * Math.sin(tick * s.speed + s.phase);
          const a = s.baseAlpha * twinkle;
          const rgb = s.hue;
          if (s.cross) {
            const arm = s.r * (2.6 + twinkle * 1.4);
            ctx.strokeStyle = `rgba(${rgb}, ${a * 0.68})`;
            ctx.lineWidth = 0.8;
            ctx.beginPath();
            ctx.moveTo(sx - arm, sy);
            ctx.lineTo(sx + arm, sy);
            ctx.moveTo(sx, sy - arm);
            ctx.lineTo(sx, sy + arm);
            ctx.stroke();
          }
          const starR = s.r * 2.5;
          const sp = starSprites.get(rgb);
          if (sp) {
            ctx.globalAlpha = Math.max(0, Math.min(1, a));
            ctx.drawImage(sp, sx - starR, sy - starR, starR * 2, starR * 2);
            ctx.globalAlpha = 1;
          } else {
            const glow = ctx.createRadialGradient(sx, sy, 0, sx, sy, starR);
            glow.addColorStop(0, `rgba(${rgb}, ${a})`);
            glow.addColorStop(1, `rgba(${rgb}, 0)`);
            ctx.fillStyle = glow;
            ctx.beginPath();
            ctx.arc(sx, sy, starR, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        // Long glowing meteors with bright star head & trailing sparks
        ctx.lineCap = "round";
        for (let i = 0; i < meteors.length; i++) {
          const m = meteors[i];
          if (m.cooldown > 0) {
            if (!reducedMotion) m.cooldown -= 1;
            continue;
          }
          const ratio = m.life / m.maxLife;
          const fade = ratio < 0.15 ? ratio / 0.15 : Math.max(0, 1 - (ratio - 0.15) / 0.85);
          const a = m.alpha * fade * (isDark ? 1 : 0.72);

          const norm = Math.hypot(m.vx, m.vy) || 1;
          const tailLen = m.len * (0.45 + 0.55 * fade);
          const tailX = m.x - (m.vx / norm) * tailLen;
          const tailY = m.y - (m.vy / norm) * tailLen;

          const headRgb = isDark
            ? m.warm
              ? "255, 236, 194"
              : "224, 242, 255"
            : m.warm
              ? "228, 168, 92"
              : "112, 162, 224";
          const tailRgb = isDark
            ? m.warm
              ? "245, 180, 110"
              : "125, 190, 255"
            : m.warm
              ? "240, 198, 138"
              : "162, 198, 238";

          // Outer soft trail bloom
          const bloom = ctx.createLinearGradient(tailX, tailY, m.x, m.y);
          bloom.addColorStop(0, `rgba(${tailRgb}, 0)`);
          bloom.addColorStop(0.7, `rgba(${tailRgb}, ${a * 0.22})`);
          bloom.addColorStop(1, `rgba(${headRgb}, ${a * 0.45})`);
          ctx.strokeStyle = bloom;
          ctx.lineWidth = m.width * 3.0;
          ctx.beginPath();
          ctx.moveTo(tailX, tailY);
          ctx.lineTo(m.x, m.y);
          ctx.stroke();

          // Crisp core streak
          const core = ctx.createLinearGradient(tailX, tailY, m.x, m.y);
          core.addColorStop(0, `rgba(${tailRgb}, 0)`);
          core.addColorStop(0.6, `rgba(${tailRgb}, ${a * 0.55})`);
          core.addColorStop(1, `rgba(${headRgb}, ${a})`);
          ctx.strokeStyle = core;
          ctx.lineWidth = m.width;
          ctx.beginPath();
          ctx.moveTo(tailX, tailY);
          ctx.lineTo(m.x, m.y);
          ctx.stroke();

          // Luminous meteor head orb
          const headGlow = ctx.createRadialGradient(m.x, m.y, 0, m.x, m.y, 7.5);
          headGlow.addColorStop(0, `rgba(255, 255, 255, ${a})`);
          headGlow.addColorStop(0.35, `rgba(${headRgb}, ${a * 0.68})`);
          headGlow.addColorStop(1, `rgba(${tailRgb}, 0)`);
          ctx.fillStyle = headGlow;
          ctx.beginPath();
          ctx.arc(m.x, m.y, 7.5, 0, Math.PI * 2);
          ctx.fill();

          if (!reducedMotion) {
            if (Math.random() < 0.35 && meteorSparks.length < 28) {
              meteorSparks.push({
                x: m.x - (m.vx / norm) * (4 + Math.random() * 14),
                y: m.y - (m.vy / norm) * (4 + Math.random() * 14),
                vx: m.vx * 0.08 + (Math.random() - 0.5) * 0.6,
                vy: m.vy * 0.08 + (Math.random() - 0.5) * 0.6,
                alpha: a * 0.72,
                r: 0.7 + Math.random() * 0.9,
              });
            }
            m.x += m.vx;
            m.y += m.vy;
            m.life += 1;
            if (m.life >= m.maxLife || m.x < -120 || m.y > height + 120) {
              meteors[i] = spawnMeteor(false);
            }
          }
        }

        // Trailing ember sparks
        for (let i = meteorSparks.length - 1; i >= 0; i--) {
          const sp = meteorSparks[i];
          ctx.fillStyle = isDark
            ? `rgba(219, 238, 255, ${sp.alpha})`
            : `rgba(134, 174, 224, ${sp.alpha})`;
          ctx.beginPath();
          ctx.arc(sp.x, sp.y, sp.r, 0, Math.PI * 2);
          ctx.fill();
          if (!reducedMotion) {
            sp.x += sp.vx;
            sp.y += sp.vy;
            sp.alpha -= 0.03;
            if (sp.alpha <= 0.01) meteorSparks.splice(i, 1);
          }
        }
      } else {
        // =====================================================================
        // FIREFLIES: drifting bokeh orbs + periodic luminous dandelion-burst waves
        // =====================================================================
        const getLightPalette = (warmth: number) =>
          warmth < 0.42
            ? { core: "154, 198, 72", mid: "184, 220, 114", outer: "198, 230, 140" }
            : warmth < 0.74
              ? { core: "228, 162, 86", mid: "242, 194, 134", outer: "246, 210, 162" }
              : { core: "108, 176, 220", mid: "148, 204, 236", outer: "178, 220, 244" };

        const drawOrb = (
          x: number,
          y: number,
          coreR: number,
          haloR: number,
          a: number,
          warmth: number,
          bokeh: boolean
        ) => {
          if (a <= 0.01) return;
          const spriteKey = isDark
            ? `dark-${warmth > 0.45 ? "warm" : "cool"}-${bokeh ? "bokeh" : "sharp"}`
            : `light-${warmth < 0.42 ? "p0" : warmth < 0.74 ? "p1" : "p2"}-${bokeh ? "bokeh" : "sharp"}`;
          const sp = fireflySprites[spriteKey];
          if (sp) {
            ctx.globalAlpha = Math.min(1, a);
            ctx.drawImage(sp, x - haloR, y - haloR, haloR * 2, haloR * 2);
            ctx.globalAlpha = 1;
          } else {
            const halo = ctx.createRadialGradient(x, y, 0, x, y, haloR);
            if (isDark) {
              const outerRgb = warmth > 0.45 ? "226, 212, 128" : "202, 232, 148";
              const midRgb = warmth > 0.45 ? "250, 232, 152" : "232, 248, 178";
              halo.addColorStop(0, `rgba(255, 253, 232, ${Math.min(0.98, a * (bokeh ? 0.58 : 1.08))})`);
              halo.addColorStop(0.2, `rgba(${midRgb}, ${a * (bokeh ? 0.42 : 0.68)})`);
              halo.addColorStop(0.55, `rgba(${outerRgb}, ${a * (bokeh ? 0.16 : 0.22)})`);
              halo.addColorStop(1, `rgba(${outerRgb}, 0)`);
            } else {
              const lp = getLightPalette(warmth);
              halo.addColorStop(0, `rgba(${lp.core}, ${a * (bokeh ? 0.26 : 0.52)})`);
              halo.addColorStop(0.25, `rgba(${lp.mid}, ${a * (bokeh ? 0.22 : 0.34)})`);
              halo.addColorStop(0.62, `rgba(${lp.outer}, ${a * (bokeh ? 0.11 : 0.14)})`);
              halo.addColorStop(1, `rgba(${lp.outer}, 0)`);
            }
            ctx.fillStyle = halo;
            ctx.beginPath();
            ctx.arc(x, y, haloR, 0, Math.PI * 2);
            ctx.fill();
          }

          if (!bokeh) {
            const lp = getLightPalette(warmth);
            ctx.fillStyle = isDark
              ? `rgba(255, 254, 240, ${Math.min(1, a * 1.15)})`
              : `rgba(${lp.core}, ${Math.min(0.75, a * 0.72)})`;
            ctx.beginPath();
            ctx.arc(x, y, coreR, 0, Math.PI * 2);
            ctx.fill();
          }
        };

        // Fixed poetic anchor right on the sidebar vertical divider border
        if (tick % 15 === 1) {
          refreshFireflyAnchor();
        }
        const anchorX = cachedAnchorX;
        const anchorY = height * 0.57;

        // Periodic divider seam charge -> luminous expanding circle + firefly cloud burst
        if (!reducedMotion) {
          if (seamFlash > 0) {
            seamFlash = Math.max(0, seamFlash - 0.022);
          }
          if (seamCharge > 0) {
            seamCharge += 0.036;
            if (seamCharge >= 1) {
              triggerFireflyBurst(anchorX, anchorY, 0.32 + Math.random() * 0.35);
              seamCharge = 0;
              burstCooldown = 260 + Math.floor(Math.random() * 140);
            }
          } else {
            burstCooldown -= 1;
            if (burstCooldown <= 0) {
              seamCharge = 0.04;
            }
          }
        }

        // Glowing luminous highlight segment pinned directly to the sidebar divider border
        if (cachedHasDivider) {
          const idleBreath = 0.32 + 0.12 * Math.sin(tick * 0.04);
          const seamEnergy = Math.min(1, Math.max(idleBreath, seamCharge * 0.95, seamFlash));
          const segHalfH = 22 + seamEnergy * 20;

          // Soft warm aura embracing the glowing seam segment
          ctx.save();
          ctx.translate(anchorX, anchorY);
          ctx.scale(0.58, 1);
          const seamAura = ctx.createRadialGradient(0, 0, 0, 0, 0, segHalfH * 1.45);
          if (isDark) {
            seamAura.addColorStop(0, `rgba(255, 246, 206, ${seamEnergy * 0.42})`);
            seamAura.addColorStop(0.42, `rgba(244, 210, 128, ${seamEnergy * 0.2})`);
            seamAura.addColorStop(1, "rgba(244, 210, 128, 0)");
          } else {
            seamAura.addColorStop(0, `rgba(228, 174, 86, ${seamEnergy * 0.28})`);
            seamAura.addColorStop(0.5, `rgba(240, 200, 128, ${seamEnergy * 0.12})`);
            seamAura.addColorStop(1, "rgba(240, 200, 128, 0)");
          }
          ctx.fillStyle = seamAura;
          ctx.beginPath();
          ctx.arc(0, 0, segHalfH * 1.45, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();

          // Soft outer luminous bar along the 1px vertical divider
          const outerGrad = ctx.createLinearGradient(
            anchorX,
            anchorY - segHalfH,
            anchorX,
            anchorY + segHalfH
          );
          if (isDark) {
            outerGrad.addColorStop(0, "rgba(244, 210, 128, 0)");
            outerGrad.addColorStop(0.28, `rgba(248, 224, 152, ${seamEnergy * 0.48})`);
            outerGrad.addColorStop(0.5, `rgba(255, 252, 232, ${seamEnergy * 0.82})`);
            outerGrad.addColorStop(0.72, `rgba(248, 224, 152, ${seamEnergy * 0.48})`);
            outerGrad.addColorStop(1, "rgba(244, 210, 128, 0)");
          } else {
            outerGrad.addColorStop(0, "rgba(218, 158, 72, 0)");
            outerGrad.addColorStop(0.3, `rgba(226, 168, 82, ${seamEnergy * 0.42})`);
            outerGrad.addColorStop(0.5, `rgba(255, 242, 202, ${seamEnergy * 0.8})`);
            outerGrad.addColorStop(0.7, `rgba(226, 168, 82, ${seamEnergy * 0.42})`);
            outerGrad.addColorStop(1, "rgba(218, 158, 72, 0)");
          }
          ctx.lineCap = "round";
          ctx.strokeStyle = outerGrad;
          ctx.lineWidth = 3.2;
          ctx.beginPath();
          ctx.moveTo(anchorX, anchorY - segHalfH);
          ctx.lineTo(anchorX, anchorY + segHalfH);
          ctx.stroke();

          // Razor-crisp bright core highlight filament right on the sidebar edge
          const coreHalfH = segHalfH * 0.68;
          const coreGrad = ctx.createLinearGradient(
            anchorX,
            anchorY - coreHalfH,
            anchorX,
            anchorY + coreHalfH
          );
          if (isDark) {
            coreGrad.addColorStop(0, "rgba(255, 252, 232, 0)");
            coreGrad.addColorStop(0.5, `rgba(255, 254, 244, ${Math.min(1, seamEnergy * 1.05)})`);
            coreGrad.addColorStop(1, "rgba(255, 252, 232, 0)");
          } else {
            coreGrad.addColorStop(0, "rgba(214, 148, 58, 0)");
            coreGrad.addColorStop(0.5, `rgba(214, 148, 58, ${Math.min(0.95, seamEnergy * 0.9)})`);
            coreGrad.addColorStop(1, "rgba(214, 148, 58, 0)");
          }
          ctx.strokeStyle = coreGrad;
          ctx.lineWidth = 1.25;
          ctx.beginPath();
          ctx.moveTo(anchorX, anchorY - coreHalfH);
          ctx.lineTo(anchorX, anchorY + coreHalfH);
          ctx.stroke();
        }

        // Grand expanding circular ripple ring(s) growing outward from the divider burst point
        for (let i = burstWaves.length - 1; i >= 0; i--) {
          const w = burstWaves[i];
          const progress = Math.min(1, w.r / w.maxR);
          const fade = Math.pow(Math.max(0, 1 - progress), 1.25);
          const a = w.alpha * fade;

          if (a > 0.008) {
            const ringRgb = isDark
              ? w.warmth > 0.45
                ? "246, 226, 146"
                : "218, 240, 154"
              : w.warmth > 0.45
                ? "226, 166, 86"
                : "156, 198, 78";

            // Soft central flash mist during early expansion
            if (progress < 0.45) {
              const mistA = (1 - progress / 0.45) * a * 0.55;
              const mistR = Math.max(24, w.r * 0.72);
              const mist = ctx.createRadialGradient(w.x, w.y, 0, w.x, w.y, mistR);
              mist.addColorStop(0, isDark ? `rgba(255, 252, 226, ${mistA})` : `rgba(${ringRgb}, ${mistA * 0.65})`);
              mist.addColorStop(0.5, `rgba(${ringRgb}, ${mistA * 0.25})`);
              mist.addColorStop(1, `rgba(${ringRgb}, 0)`);
              ctx.fillStyle = mist;
              ctx.beginPath();
              ctx.arc(w.x, w.y, mistR, 0, Math.PI * 2);
              ctx.fill();
            }

            // Wide feathered halo band hugging the expanding circle
            ctx.strokeStyle = `rgba(${ringRgb}, ${a * (isDark ? 0.16 : 0.14)})`;
            ctx.lineWidth = 10 * (1 - progress * 0.35);
            ctx.beginPath();
            ctx.arc(w.x, w.y, w.r, 0, Math.PI * 2);
            ctx.stroke();

            // Crisp luminous expanding outer circle ring (the signature expanding ring!)
            ctx.strokeStyle = isDark
              ? `rgba(248, 250, 206, ${a * 0.56})`
              : `rgba(${ringRgb}, ${a * 0.52})`;
            ctx.lineWidth = Math.max(0.75, 1.55 * (1 - progress * 0.45));
            ctx.beginPath();
            ctx.arc(w.x, w.y, w.r, 0, Math.PI * 2);
            ctx.stroke();

            // Subtle trailing inner echo ring
            if (w.r > 26) {
              ctx.strokeStyle = `rgba(${ringRgb}, ${a * 0.24})`;
              ctx.lineWidth = 0.9;
              ctx.beginPath();
              ctx.arc(w.x, w.y, w.r * 0.78, 0, Math.PI * 2);
              ctx.stroke();
            }
          }

          if (!reducedMotion) {
            // Smooth majestic ease-out expansion over ~2.8s
            w.r += (w.maxR - w.r) * 0.02 + 0.95;
            if (w.r >= w.maxR) burstWaves.splice(i, 1);
          }
        }

        // Released burst fireflies radiating outward inside & behind the expanding ring
        for (let i = burstOrbs.length - 1; i >= 0; i--) {
          const b = burstOrbs[i];
          const ratio = b.life / b.maxLife;
          const env =
            ratio < 0.07
              ? ratio / 0.07
              : Math.max(0, Math.pow(1 - (ratio - 0.07) / 0.93, 1.3));
          const twinkle = 0.65 + 0.35 * Math.sin(tick * 0.09 + b.phase);
          const a = b.alpha * env * twinkle;
          drawOrb(b.x, b.y, b.coreR, b.haloR * (0.85 + 0.25 * env), a, b.warmth, b.bokeh);

          if (!reducedMotion) {
            b.vx *= 0.98;
            b.vy = b.vy * 0.98 - 0.0045;
            b.x += b.vx + Math.sin(tick * 0.03 + b.phase) * 0.16;
            b.y += b.vy + Math.cos(tick * 0.025 + b.phase) * 0.12;
            b.life += 1;
            if (b.life >= b.maxLife) burstOrbs.splice(i, 1);
          }
        }

        // Ambient drifting fireflies
        for (const f of fireflies) {
          const pulse = 0.45 + 0.55 * (0.5 + 0.5 * Math.sin(tick * f.pulseSpeed + f.phase));
          const a = f.alpha * pulse;
          const lp = getLightPalette(f.warmth);

          if (!f.bokeh && f.trail.length > 1) {
            for (let t = 0; t < f.trail.length; t++) {
              const tp = f.trail[t];
              const ta = (t / f.trail.length) * a * (isDark ? 0.24 : 0.16);
              ctx.fillStyle = isDark
                ? `rgba(232, 238, 160, ${ta})`
                : `rgba(${lp.mid}, ${ta})`;
              ctx.beginPath();
              ctx.arc(tp.x, tp.y, f.coreR * 0.75, 0, Math.PI * 2);
              ctx.fill();
            }
          }

          drawOrb(f.x, f.y, f.coreR, f.haloR, a, f.warmth, f.bokeh);

          if (!reducedMotion) {
            if (!f.bokeh && tick % 2 === 0) {
              f.trail.push({ x: f.x, y: f.y });
              if (f.trail.length > 7) f.trail.shift();
            }
            f.x += f.vx + Math.sin(tick * 0.011 + f.driftPhase) * (f.bokeh ? 0.18 : 0.34);
            f.y += f.vy + Math.cos(tick * 0.013 + f.phase) * (f.bokeh ? 0.14 : 0.28);
            if (f.x < -f.haloR) f.x = width + f.haloR;
            if (f.x > width + f.haloR) f.x = -f.haloR;
            if (f.y < -f.haloR) f.y = height + f.haloR;
            if (f.y > height + f.haloR) f.y = -f.haloR;
          }
        }
      }

      if (!reducedMotion) {
        frameId = window.requestAnimationFrame(renderFrame);
      }
    };

    if (!pausedRef.current) {
      frameId = window.requestAnimationFrame(renderFrame);
    }

    const onWake = () => {
      if (document.hidden || pausedRef.current) return;
      resize();
      if (!reducedMotion && frameId === 0) {
        frameId = window.requestAnimationFrame(renderFrame);
      }
    };
    wakeRef.current = onWake;

    const ro =
      typeof ResizeObserver !== "undefined"
        ? new ResizeObserver(() => resize())
        : null;
    ro?.observe(canvas);
    window.addEventListener("resize", resize);
    window.addEventListener("focus", onWake);
    document.addEventListener("visibilitychange", onWake);
    canvas.addEventListener("contextrestored", onWake);

    return () => {
      wakeRef.current = null;
      if (frameId) window.cancelAnimationFrame(frameId);
      ro?.disconnect();
      window.removeEventListener("resize", resize);
      window.removeEventListener("focus", onWake);
      document.removeEventListener("visibilitychange", onWake);
      canvas.removeEventListener("contextrestored", onWake);
    };
  }, [effect, theme]);

  if (effect === "off") return null;

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 z-30 h-full w-full"
      style={{
        mixBlendMode: theme === "dark" ? "screen" : "normal",
      }}
    />
  );
}
