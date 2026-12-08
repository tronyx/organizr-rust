<script lang="ts">
  // The content of the Debug Area dialog (issue #12, D-220): what the page knows about the
  // install, the request, the account and single sign-on, with a button that copies it as
  // text for a support request.
  import { debugReport, debugSections, debugText } from '../lib/debugArea';
  import { session } from '../lib/session.svelte';

  const sections = $derived(
    session.launch ? debugSections(session.launch, location.protocol === 'https:') : [],
  );
  let copied = $state<string | null>(null);

  async function copy() {
    try {
      await navigator.clipboard.writeText(debugReport(sections));
      copied = 'Copied.';
    } catch {
      copied = 'The browser did not allow the copy. Select the text and copy it.';
    }
  }
</script>

<div class="mt-4 space-y-4">
  <p class="whitespace-normal">
    What Organizr knows about this install, your request and your account. It holds no password,
    token or cookie value, so you can paste it into a support request.
  </p>
  <div class="flex flex-wrap items-center gap-2">
    <button type="button" class="btn btn-sm btn-primary" onclick={copy}>Copy</button>
    {#if copied}<span role="status" class="text-sm">{copied}</span>{/if}
  </div>
  {#each sections as section (section.title)}
    <section class="space-y-1">
      <h3 class="font-semibold">{section.title}</h3>
      <table class="table table-sm">
        <tbody>
          {#each section.rows as [label, value] (label)}
            <tr>
              <th scope="row" class="w-1/2 text-base font-normal">{label}</th>
              <td class="text-base break-all">{debugText(value)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/each}
</div>
