<script lang="ts">
  import { terminal } from 'yeoul/svelte'
  let { log } = $props()
  let fontSize = $state(13)
  let shown = $state(true)
  Object.assign(window, { larger: () => (fontSize = 26), hide: () => (shown = false) })
</script>

{#if shown}
  <div
    style="width: 100%; height: 100%"
    use:terminal={{
      options: { fontSize },
      onData: (text) => log.push(`data ${fontSize} ${text}`),
      onReady: (it) => {
        log.push('ready')
        Object.assign(window, { it })
        return () => log.push('left')
      },
    }}
  ></div>
{/if}
