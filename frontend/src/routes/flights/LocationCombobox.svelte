<!--
  @component
  Searchable picker for a launch or landing site. Typing filters the locations by name and
  country code; clearing the text deselects the location.
-->
<script lang="ts">
  import {Combobox} from 'bits-ui';

  import CountryFlag from '#lib/components/CountryFlag.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {filterLocations} from '#lib/location-search.ts';

  import type {FlightLocation} from './api';

  interface Props {
    /**
     * ID of the text input, for the label.
     */
    id: string;
    locations: readonly FlightLocation[];
    selected: FlightLocation | undefined;
    /**
     * Font Awesome icon shown in the input.
     */
    icon: `fa-${string}`;
  }

  let {id, locations, selected = $bindable(), icon}: Props = $props();

  let open = $state(false);

  // The text the locations are filtered by. Kept separate from the input text, so that opening
  // the list with a location selected shows all locations.
  let query = $state('');
  const matchingLocations = $derived(filterLocations(locations, query));

  // Shows the selected location, overridden while the user types
  let inputText = $derived(selected?.name ?? '');

  // The flag and elevation of the selected location are shown unless the user is typing
  const shownLocation = $derived(selected?.name === inputText ? selected : undefined);

  function selectById(value: string): void {
    selected = locations.find((location) => String(location.id) === value);
  }

  function handleInput(text: string): void {
    inputText = text;
    query = text;
    open = true;
    // Clearing the text deselects the location
    if (text.trim() === '') {
      selected = undefined;
    }
  }

  /**
   * Discard typed text that didn't lead to a selection, when the list closes.
   */
  function applyInput(): void {
    inputText = selected?.name ?? '';
    query = '';
  }

  function handleOpenChange(isOpen: boolean): void {
    if (!isOpen) {
      applyInput();
    }
  }

  function handleBlur(event: FocusEvent): void {
    // Bits UI keeps the focus in the input when selecting an item, and closes the list on outside
    // clicks. But the focus can also leave without closing the list, e.g. when hiding the keyboard
    // on iOS.
    const target = event.relatedTarget;
    if (target instanceof Element && target.closest('[data-combobox-content]') !== null) {
      return;
    }
    open = false;
    applyInput();
  }
</script>

<Combobox.Root
  type="single"
  bind:value={() => (selected === undefined ? '' : String(selected.id)), selectById}
  bind:open
  onOpenChange={handleOpenChange}
  allowDeselect={false}
>
  <div class="control is-expanded has-icons-left has-icons-right">
    <Combobox.Input
      {id}
      oninput={(event) => handleInput(event.currentTarget.value)}
      onclick={() => (open = true)}
      onblur={handleBlur}
    >
      {#snippet child({props})}
        <input
          {...props}
          class="input"
          class:has-location-details={shownLocation !== undefined}
          autocomplete="off"
          value={inputText}
        />
      {/snippet}
    </Combobox.Input>
    <div class="icon is-small is-left">
      <i class="fa-solid {icon}"></i>
    </div>
    {#if shownLocation !== undefined}
      <span class="selected-flag"><CountryFlag countryCode={shownLocation.countryCode} /></span>
      <span class="selected-elevation">{shownLocation.elevation} m</span>
    {/if}
    <Combobox.Trigger
      class="icon is-small is-right toggle"
      tabindex={-1}
      aria-label={$i18n.t('flight.action--show-locations')}
    >
      <i class="fa-solid fa-chevron-down"></i>
    </Combobox.Trigger>
  </div>
  <Combobox.Portal>
    <Combobox.Content sideOffset={4}>
      {#snippet child({props, wrapperProps, open: isOpen})}
        {#if isOpen}
          <div {...wrapperProps}>
            <!-- Bulma defines the dropdown styles within `.dropdown` -->
            <div class="dropdown">
              <div {...props} class="dropdown-content">
                <!-- Bits UI scrolls the keyboard highlight into view within the viewport -->
                <Combobox.Viewport>
                  {#snippet child({props: viewportProps})}
                    <!-- Omit the viewport attribute: Bits UI styles it to hide the scrollbar -->
                    <div {...viewportProps} data-combobox-viewport={undefined} class="viewport">
                      {#each matchingLocations as location (location.id)}
                        <Combobox.Item value={String(location.id)} label={location.name}>
                          {#snippet child({props: itemProps, selected: isSelected})}
                            <div {...itemProps} class="dropdown-item">
                              <CountryFlag countryCode={location.countryCode} />
                              <span class="name">{location.name}</span>
                              <span class="elevation">{location.elevation} m</span>
                              <span class="check">
                                {#if isSelected}<i class="fa-solid fa-check"></i>{/if}
                              </span>
                            </div>
                          {/snippet}
                        </Combobox.Item>
                      {:else}
                        <div class="dropdown-item">
                          {$i18n.t('flight.prose--no-matching-location')}
                        </div>
                      {/each}
                    </div>
                  {/snippet}
                </Combobox.Viewport>
              </div>
            </div>
          </div>
        {/if}
      {/snippet}
    </Combobox.Content>
  </Combobox.Portal>
</Combobox.Root>

<style>
  /* Bulma disables pointer events on input icons, but this one is a button */
  .control :global(.toggle) {
    pointer-events: auto;
    cursor: pointer;
    background: none;
    border: none;
  }

  /* Flag and elevation of the selected location, placed like the input icons */
  .selected-flag,
  .selected-elevation {
    position: absolute;
    top: 0;
    z-index: 4;
    display: flex;
    align-items: center;
    height: var(--bulma-input-height);
    pointer-events: none;
  }

  .selected-flag {
    left: var(--bulma-input-height);
  }

  .selected-elevation {
    right: var(--bulma-input-height);
    color: var(--bulma-text-weak);
  }

  .control .input.has-location-details {
    padding-left: calc(var(--bulma-input-height) + 1.5em);
    padding-right: calc(var(--bulma-input-height) + 5em);
  }

  .dropdown-content {
    /* Bits UI applies the z-index to the positioned wrapper */
    z-index: var(--bulma-dropdown-content-z);
    width: var(--bits-combobox-anchor-width);
  }

  .viewport {
    max-height: min(20rem, var(--bits-combobox-content-available-height));
  }

  .dropdown-item {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding-inline-end: 1rem;
    cursor: pointer;
    /* Bulma only applies this background to link and button items */
    background-color: hsl(
      var(--bulma-dropdown-item-h),
      var(--bulma-dropdown-item-s),
      calc(var(--bulma-dropdown-item-background-l) + var(--bulma-dropdown-item-background-l-delta))
    );
  }

  .dropdown-item[data-highlighted] {
    --bulma-dropdown-item-background-l-delta: var(--bulma-dropdown-item-hover-background-l-delta);
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .elevation {
    color: var(--bulma-text-weak);
  }

  .check {
    width: 1em;
  }
</style>
