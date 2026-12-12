/**
 * macOS variant of the icon: the artwork shrinks to Apple's 824 px icon body
 * on a 1024 px canvas and gets a soft drop shadow, so it matches the size of
 * other apps in the Dock.
 */
export function macosVariant(source) {
  const inner = source.replace(/^[\s\S]*?<svg[^>]*>/u, '').replace(/<\/svg>\s*$/u, '');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs>
    <filter id="macos-shadow" x="-10%" y="-10%" width="120%" height="125%">
      <feDropShadow dx="0" dy="12" stdDeviation="14" flood-color="#000" flood-opacity="0.3" />
    </filter>
  </defs>
  <g filter="url(#macos-shadow)">
    <svg x="100" y="100" width="824" height="824" viewBox="0 0 1024 1024">${inner}</svg>
  </g>
</svg>`;
}
