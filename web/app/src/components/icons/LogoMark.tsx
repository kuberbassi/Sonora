import { useId } from 'react';
import markSvg from '@/assets/logo-mark.svg?raw';

// Sonora Prism Silver on the graphite tile.
const markup = markSvg.replace(/width="\d+" height="\d+"/, 'width="100%" height="100%"');
// The transparent mark keeps the same Prism Silver gradient.
// The tile leaves room around the wave, so the bare wave is drawn from a square box around it.
const bareMarkup = markup
  .replace(/<rect[^>]*\/>/, '')
  .replace(/viewBox="[^"]*"/, 'viewBox="157 157 710 710"');

export function LogoMark({ size = 20, className, bare = false }: { size?: number; className?: string; bare?: boolean }) {
  const id = useId();
  const svg = (bare ? bareMarkup : markup).replaceAll('sonoraPrismSilver', `${id}-prism`).replaceAll('sonoraGraphite', `${id}-graphite`);
  return (
    <span
      aria-hidden="true"
      className={className}
      style={{ display: 'inline-flex', width: size, height: size }}
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}
