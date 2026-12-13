<script lang="ts">
  import {closeOverlay, overlay, type Overlay} from "../lib/ui.svelte";

  let {modal}: {modal: Extract<Overlay, {kind: "modal"}>} = $props();

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const values = Object.fromEntries(new FormData(e.currentTarget as HTMLFormElement)) as Record<string, string>;
    const done = modal.done;
    overlay.current = null;
    done(values);
  }
  const focusFirst = (form: HTMLFormElement) => { (form.querySelector<HTMLElement>("input") ?? form.querySelector<HTMLElement>(".btn-white"))?.focus(); };
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role (a form is the dialog, so Enter submits it) -->
<form class="modal" role="dialog" aria-modal="true" onsubmit={submit} {@attach focusFirst}>
  <h2>{modal.title}</h2>
  {#if modal.keys}<div class="keys">{#each modal.keys as [key, does]}<kbd>{key}</kbd><span>{does}</span>{/each}</div>{/if}
  {#if modal.text || modal.strong}<p class={[modal.keys && "keys-note"]}>{#if modal.strong}<b>{modal.strong}</b>{" "}{/if}{modal.text}</p>{/if}
  {#each modal.fields ?? [] as f}
    <label for="f-{f.name}">{f.label}</label>
    <input type="text" id="f-{f.name}" name={f.name} value={f.value ?? ""} placeholder={f.placeholder} list={f.options && `l-${f.name}`} autocomplete={f.options ? "off" : undefined}>
    {#if f.options}<datalist id="l-{f.name}">{#each f.options as o}<option value={o}></option>{/each}</datalist>{/if}
  {/each}
  <div class="foot">
    {#if modal.cancel !== false}<button type="button" class="btn btn-sm" onclick={closeOverlay}>Cancel</button>{/if}
    <button class="btn btn-sm btn-white">{modal.confirm ?? "Confirm"}</button>
  </div>
</form>
