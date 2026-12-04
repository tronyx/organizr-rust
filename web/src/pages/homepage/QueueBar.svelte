<script lang="ts">
  // How far a download is, as the large bar of PHP Organizr's queues: a filled bar with
  // the percent written on it.
  let {
    percent,
    name,
    tone,
  }: {
    /** A whole number from 0 to 100. */
    percent: number;
    /** What downloads, for assistive tools. */
    name: string;
    /** The color of the state of the download, or nothing for the color of the queues. */
    tone?: 'success' | 'warning' | 'error' | 'info';
  } = $props();
</script>

<div
  class="org-queue-bar {tone ? `org-queue-toned org-tone-${tone}` : ''}"
  role="progressbar"
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={percent}
  aria-label="{percent} percent of {name}"
>
  <div class="org-queue-bar-fill" style:width="{percent}%"></div>
  <span>{percent}%</span>
</div>
