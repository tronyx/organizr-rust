<script lang="ts">
  import { onMount, type Component, type Snippet } from 'svelte';
  import { fade } from 'svelte/transition';

  import { lockMinutes, startIdleLock } from './lib/idleLock';
  import { keptSettings } from './lib/keptSettings.svelte';
  import { contentFor, shownTab } from './lib/menu';
  import { loadModernStyles } from './lib/modernStyles';
  import { motion } from './lib/motion';
  import { rememberReturn } from './lib/returnTo';
  import { sceneOnPage } from './lib/scene';
  import { router, type SettingsSection } from './lib/route.svelte';
  import { session } from './lib/session.svelte';
  import { syncThemeColorSoon } from './lib/themeColor';
  import { lockAccount } from './lib/shellActions';
  import Content from './pages/Content.svelte';
  import Locked from './pages/Locked.svelte';
  import SettingsLayer from './pages/SettingsLayer.svelte';
  import Shell from './pages/Shell.svelte';
  import TabFrames from './pages/TabFrames.svelte';
  import Wizard from './pages/Wizard.svelte';

  const caller = $derived({
    loggedIn: session.loggedIn,
    canManage: session.canManage,
    canRegister: session.launch?.settings.login?.hideRegistration !== true,
    canRecover: session.launch?.settings.login?.disableRecoverPass !== true,
    defaultSettingsTab: session.launch?.settings.misc.defaultSettingsTab,
  });
  const content = $derived(contentFor(router.route, session.tabs, caller));
  const shown = $derived(shownTab(content, router.route, session.tabs));
  // On the modern layout: whether the page lets the scene of a scene theme show, and
  // whether the page hides all of it (then the scene stands still).
  const scene = $derived(sceneOnPage(content));

  // The settings stay loaded behind every other page once they were open, as in PHP
  // Organizr (issue #49). They go when the person may no longer manage the install.
  let keptSection: SettingsSection | null = null;
  const settingsSection = $derived.by(() => {
    if (!session.canManage) {
      keptSection = null;
    } else if (content.kind === 'settings') {
      keptSection = content.section;
    }
    return keptSection;
  });
  // Unsaved changes in the settings hold a move back only when the move takes their page
  // off the screen for another page of the settings: behind any other page they stay.
  $effect(() => {
    keptSettings.keeps = (next) => {
      if (content.kind !== 'settings') {
        return true;
      }
      const after = contentFor(next, session.tabs, caller);
      return after.kind !== 'settings' || after.section === content.section;
    };
    return () => {
      keptSettings.keeps = () => false;
    };
  });

  // The modern shell comes in its own chunk, so people of the OG layout never load it.
  let ModernShell = $state<Component<{
    children: Snippet;
    shown: number | undefined;
    covered: boolean;
  }> | null>(null);
  // A chunk or style sheet that does not load (after an update, a cached page may ask for
  // an old one) leaves the person with the original shell, which always works.
  let shellFailed = $state(false);
  let stylesFailed = $state(false);
  const modern = $derived(session.look.layout === 'modern' && !shellFailed && !stylesFailed);

  // The rules of the modern layout come in their own style sheet, so people of the OG
  // layout never load them either. Every screen of the modern layout, also the set-up
  // wizard and the lock screen outside the modern shell, waits for them, so that nothing
  // is drawn before its rules apply, also when the chunk of the shell did not load.
  let modernStyled = $state(false);
  const waitingForStyles = $derived(
    session.look.layout === 'modern' && !modernStyled && !stylesFailed,
  );

  $effect(() => {
    if (waitingForStyles) {
      void loadModernStyles().then(
        () => {
          modernStyled = true;
          syncThemeColorSoon();
        },
        () => {
          stylesFailed = true;
        },
      );
    }
  });

  $effect(() => {
    if (modern && !ModernShell) {
      void import('./pages/ModernShell.svelte').then(
        (module) => {
          ModernShell = module.default;
        },
        () => {
          shellFailed = true;
        },
      );
    }
  });

  // The Inactivity Lock. It starts again only when its minutes change, so a reload of the
  // session does not count as activity.
  const idleMinutes = $derived(lockMinutes(session.launch));
  $effect(() => {
    const minutes = idleMinutes;
    if (minutes === null) {
      return;
    }
    return startIdleLock(minutes, {
      lock: lockAccount,
      lockedElsewhere: () => void session.load(),
    });
  });

  onMount(() => {
    void session.load().then(() => {
      // A reverse proxy may have sent the person here, with the address to go back to.
      rememberReturn(window.location.search, window.location.host, session.loggedIn);
    });
  });
</script>

{#if session.launch && waitingForStyles}
  <main class="grid min-h-screen place-items-center">
    <span class="loading loading-spinner loading-lg" role="status" aria-label="Loading"></span>
  </main>
{:else if session.launch && session.needsSetUp}
  <Wizard />
{:else if session.locked}
  <Locked />
{:else if session.launch && modern}
  {#if ModernShell}
    <ModernShell shown={shown?.id} covered={scene.covered}>
      <!-- The frames and the settings stay loaded below every other page. -->
      <TabFrames
        tabs={session.tabs}
        shown={content.kind === 'frame' ? content.tab.id : undefined}
      />
      {#if settingsSection}
        <SettingsLayer
          section={settingsSection}
          shown={content.kind === 'settings'}
          class={[
            'm-page bg-base-100 absolute inset-0 overflow-auto',
            scene.clear && 'm-page-clear',
          ]}
        />
      {/if}
      {#if content.kind !== 'frame' && content.kind !== 'settings'}
        {#key router.route}
          <div
            class={[
              'm-page bg-base-100 absolute inset-0 overflow-auto',
              scene.clear && 'm-page-clear',
            ]}
            in:fade={{ duration: motion(150) }}
          >
            <Content {content} />
          </div>
        {/key}
      {/if}
    </ModernShell>
  {:else}
    <main class="grid min-h-screen place-items-center">
      <span class="loading loading-spinner loading-lg" role="status" aria-label="Loading"></span>
    </main>
  {/if}
{:else if session.launch}
  <Shell shown={shown?.id}>
    <!-- The frames and the settings stay loaded below every other page. -->
    <TabFrames tabs={session.tabs} shown={content.kind === 'frame' ? content.tab.id : undefined} />
    {#if settingsSection}
      <SettingsLayer
        section={settingsSection}
        shown={content.kind === 'settings'}
        class="bg-base-100 absolute inset-0 overflow-auto"
      />
    {/if}
    {#if content.kind !== 'frame' && content.kind !== 'settings'}
      <div class="bg-base-100 absolute inset-0 overflow-auto">
        <Content {content} />
      </div>
    {/if}
  </Shell>
{:else if session.error}
  <main class="grid min-h-screen place-items-center p-4">
    <div class="w-full max-w-md space-y-4">
      <div role="alert" class="alert alert-error">
        <span>{session.error}</span>
      </div>
      <button class="btn btn-primary" onclick={() => session.load()} disabled={session.loading}>
        Try again
      </button>
    </div>
  </main>
{:else}
  <main class="grid min-h-screen place-items-center">
    <span class="loading loading-spinner loading-lg" aria-label="Loading"></span>
  </main>
{/if}
