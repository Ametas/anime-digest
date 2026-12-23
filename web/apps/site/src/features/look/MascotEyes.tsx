import { useId } from 'react';
import { type EyeMarks, GLOW, glowGain, glowValue, HAZE, parseColor } from './eyeGlow';

/** Шлейфы дымки от центра глаза наружу и вверх (длина около 100 единиц контура); у левого глаза из двух отражены по горизонтали. */
const PLUMES = [
  'M2 -2 C30 -8 52 -30 70 -62 S92 -96 104 -100',
  'M4 0 C34 0 62 -14 84 -38 S104 -62 112 -58',
  'M0 -4 C10 -30 20 -60 38 -84 S60 -104 72 -108',
  'M6 2 C40 8 70 0 92 -16 S108 -30 116 -24',
];

/**
 * Глаза фонового маскота по docs/mascot-eye-glow.md: за радужкой два радиальных ореола, сама радужка (кольца и зрачок), позади всего — дымка.
 * Сила — регулятор 28 % через автокоррекцию по яркости цвета (тусклым цветам больше усиления), дымка — 64 % без усиления.
 * SVG в координатах контура (1024 × 1536) лежит в той же рамке, что и маска, поэтому двигается и масштабируется вместе с ней. Статично, без кадров.
 */
export function MascotEyes({ marks, color }: { marks: EyeMarks; color: string }) {
  const uid = useId().replace(/:/g, '');
  const rgb = parseColor(color) ?? parseColor(marks.color)!;
  const v = glowValue(GLOW, glowGain(rgb));
  const leftX = Math.min(...marks.eyes.map((e) => e[0]));
  return (
    <svg viewBox="0 0 1024 1536" aria-hidden="true" focusable="false">
      <defs>
        <radialGradient id={`${uid}g`}>
          <stop offset="0" stopColor={color} />
          <stop offset="1" stopColor={color} stopOpacity="0" />
        </radialGradient>
        {/* поле фильтра шире шлейфов: размытие не обрезается по краям */}
        <filter id={`${uid}b`} x="-60%" y="-60%" width="220%" height="220%">
          <feGaussianBlur stdDeviation="3" />
        </filter>
      </defs>
      <g opacity={HAZE} filter={`url(#${uid}b)`} fill="none" stroke={color} strokeWidth="9" strokeLinecap="round" strokeOpacity="0.2">
        {marks.eyes.map(([cx, cy], i) => (
          <g key={i} transform={`translate(${cx} ${cy}) scale(${marks.eyes.length > 1 && cx === leftX ? -1 : 1} 1)`}>
            {PLUMES.map((d) => <path key={d} d={d} />)}
          </g>
        ))}
      </g>
      {marks.eyes.map(([cx, cy, angle, rx, ry], i) => (
        <g key={i} transform={`translate(${cx} ${cy}) rotate(${angle})`} opacity={Math.min(1, 1.3 * v)}>
          <ellipse rx={rx * (3 + 3 * v)} ry={ry * (3 + 4 * v)} fill={`url(#${uid}g)`} opacity={0.25 + 0.45 * v} />
          <ellipse rx={1.9 * rx} ry={1.75 * ry} fill={`url(#${uid}g)`} />
          <g transform={`scale(${rx} ${ry})`}>
            <circle r="0.94" fill={color} />
            {(marks.pupil === 'round' ? [0.77, 0.49] : [0.86]).map((r) => <circle key={r} r={r} className="ring" />)}
            {marks.pupil === 'round' ? <circle r="0.3" className="pupil" /> : <ellipse rx="0.14" ry="0.8" className="pupil" />}
          </g>
        </g>
      ))}
    </svg>
  );
}
