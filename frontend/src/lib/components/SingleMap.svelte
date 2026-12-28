<!-- Map showing a single location. May be editable. -->
<script lang="ts">
  import type {LngLatLike} from 'maplibre-gl';

  import type {f64} from '#lib/number-types.ts';

  import BaseMap from './BaseMap.svelte';
  import {DEFAULT_MAP_CENTER, type Position} from './map';

  export let latitude: f64 | null = null;
  export let longitude: f64 | null = null;
  export let editable: boolean = false;
  export let center: LngLatLike = DEFAULT_MAP_CENTER;
  export let zoom: f64 = 6;
  export let onMarkerMove: ((position: Position) => void) | undefined = undefined;
</script>

<BaseMap mode="single" bind:latitude bind:longitude {editable} {center} {zoom} {onMarkerMove} />
