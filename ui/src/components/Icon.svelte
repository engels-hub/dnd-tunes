<script module lang="ts">
  const PATHS = {
    home: '<path d="M3 10.5 12 3l9 7.5V21h-6v-6H9v6H3z"/>',
    review: '<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.5 5 2 12v7a1 1 0 0 0 1 1h18a1 1 0 0 0 1-1v-7l-3.5-7a1 1 0 0 0-.9-.6H6.4a1 1 0 0 0-.9.6z"/>',
    tracks: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
    clusters: '<circle cx="7" cy="7" r="3"/><circle cx="17" cy="7" r="3"/><circle cx="12" cy="17" r="3"/>',
    sources: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>',
    note: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
    check: '<path d="M20 6 9 17l-5-5"/>', x: '<path d="M18 6 6 18M6 6l12 12"/>',
    search: '<circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/>',
    more: '<circle cx="5" cy="12" r="1" fill="currentColor"/><circle cx="12" cy="12" r="1" fill="currentColor"/><circle cx="19" cy="12" r="1" fill="currentColor"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    ext: '<path d="M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>',
    similar: '<path d="M2 12h3l3-8 4 16 3-8h7"/>', minus: '<circle cx="12" cy="12" r="9"/><path d="M8 12h8"/>',
    back: '<path d="m15 18-6-6 6-6"/>',
    play: '<path d="M7 4v16l13-8z"/>', pause: '<path d="M8 5v14M16 5v14" stroke-width="4"/>',
    prev: '<path d="M19 5 9 12l10 7zM5 5v14"/>', next: '<path d="m5 5 10 7-10 7zM19 5v14"/>',
    repeat: '<path d="m17 2 4 4-4 4M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H3"/>',
    volume: '<path d="M11 5 6 9H2v6h4l5 4zM15.5 8.5a5 5 0 0 1 0 7"/>', down: '<path d="m6 9 6 6 6-6"/>',
    table: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
    level: '<path d="M6 20v-6M12 20V9M18 20V4"/>',
    edit: '<path d="M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>',
    library: '<path d="M4 4v16M9 4v16M14 4l6 16"/>', plus: '<path d="M12 5v14M5 12h14"/>',
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let {name, large = false}: {name: IconName; large?: boolean} = $props();
</script>

<svg class={["i", large && "lg"]} viewBox="0 0 24 24" aria-hidden="true">{@html PATHS[name]}</svg>
