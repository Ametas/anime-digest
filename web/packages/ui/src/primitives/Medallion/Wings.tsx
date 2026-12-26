import { Fragment, useId } from 'react';
import geometry from './wings.json';
import styles from './Medallion.module.css';

export type Tone = keyof typeof geometry.tiers;
type Feather = keyof typeof geometry.feathers;
type PaintName = keyof typeof geometry.paints;

/**
 * Рамка «Крылья» отдельными слоями, чтобы двигать перья, звезду и корону порознь. Геометрия — копия `frames/wings.json` из API (там из неё собирается
 * неподвижная картинка), обновляется `make frames`. Левое крыло — правое, повёрнутое на 180°.
 */
export function Wings({ tone }: { tone: Tone }) {
  const id = useId();
  const { ring, feathers, star, notch, crown, paints } = geometry;
  const tier = geometry.tiers[tone];
  const paint = (name: PaintName) => (tier.crown ? `url(#${id}${name})` : 'currentColor');
  const plumage = (names: string[]) => names.map((n) => <path key={n} d={feathers[n as Feather]} />);
  const wing = (
    <>
      <g className={styles.upper} data-part="">{plumage(tier.upper)}</g>
      <g className={styles.lower} data-part="">{plumage(tier.lower)}</g>
    </>
  );
  return (
    <svg className={styles.wings} viewBox="0 0 160 160" focusable="false">
      {tier.crown && (
        <defs>
          {Object.entries(paints).map(([name, p]) => (
            <linearGradient key={name} id={`${id}${name}`} gradientUnits="userSpaceOnUse" x1={80} y1={p.from} x2={80} y2={p.to}>
              {p.stops.map(([at, color]) => <stop key={at} offset={at} stopColor={String(color)} />)}
            </linearGradient>
          ))}
        </defs>
      )}
      {tier.star && <path className={styles.notch} d={notch} />}
      <path d={tier.star ? ring.open : ring.full} fill="none" stroke={paint('ring')} strokeWidth={2.3} />
      {tone === 'rare' && (
        <g className={styles.glint} data-part="">
          <circle cx={80} cy={80} r={53.4} pathLength={360} strokeDasharray="26 334" transform="rotate(77 80 80)" />
          <circle cx={80} cy={80} r={53.4} pathLength={360} strokeDasharray="10 350" transform="rotate(85 80 80)" />
        </g>
      )}
      {['right', 'left'].map((side) => (
        <g key={side} transform={side === 'left' ? 'rotate(180 80 80)' : undefined}>
          <g fill={paint('wing')}>{wing}</g>
          {tier.crown && <g className={styles.shine} data-part="" fill={paint('shine')}>{wing}</g>}
        </g>
      ))}
      {tier.crown && (
        <Fragment>
          <path d={crown.base} fill={paint('base')} />
          <g className={styles.crown} data-part="">
            <path d={crown.flare} fill={paint('crown')} />
            <path d={crown.star} />
          </g>
        </Fragment>
      )}
      {tier.star && <path className={styles.star} data-part="" d={star} />}
    </svg>
  );
}
