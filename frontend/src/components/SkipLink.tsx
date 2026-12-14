/**
 * Keyboard-only escape hatch past the shells' navigation. It is visually hidden
 * until focused, then appears at the top left.
 */
export default function SkipLink() {
  return (
    <a
      href="#main"
      className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-50 focus:rounded-md focus:bg-obsidian-copper focus:px-3 focus:py-2 focus:text-xs focus:font-bold focus:text-obsidian-black"
    >
      Skip to content
    </a>
  );
}
