<script lang="ts">
  import {Map, NavigationControl, Marker, setWorkerUrl, type LngLatLike} from 'maplibre-gl';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
  import {onMount, tick} from 'svelte';

  import {unreachable} from '#lib/assert.ts';
  import {MapDoubleClickDetector} from '#lib/map-helpers.ts';
  import type {f64} from '#lib/number-types.ts';
  import {reactive} from '#lib/svelte.ts';

  import {
    DEFAULT_MAP_CENTER,
    MAPBOX_ACCESS_TOKEN,
    MAPBOX_STYLE_DEFAULT,
    MAPBOX_STYLE_LIGHT,
    MAPBOX_STYLE_SATELLITE,
    MARKER_COLOR,
    SWISSTOPO_WMS_BASE_URL,
    isValidPos,
    transformMapboxUrl,
    type NamedCoordinates,
    type Position,
  } from './map';

  // Map heights
  const MAP_HEIGHT_SMALL = '400px';
  const MAP_HEIGHT_LARGE = 'max(100vh, 800px)';

  export let mode: 'single' | 'multi';

  // Common props
  export let mapMode: 'small' | 'large' = 'small';

  // Props only used for mode 'single'
  export let center: LngLatLike = DEFAULT_MAP_CENTER;
  export let zoom: f64 = 6;
  export let latitude: f64 | null = null;
  export let longitude: f64 | null = null;
  export let editable: boolean = false;
  /** Called when the user moves the marker (by dragging or double-clicking the map). */
  export let onMarkerMove: ((position: Position) => void) | undefined = undefined;

  // Props only used for mode 'multi'
  export let markers: NamedCoordinates[] = [];

  // Map type
  type MapType = 'mapbox-outdoors' | 'mapbox-satellite' | 'swisstopo' | 'swissimage';
  let mapType: MapType = 'mapbox-outdoors';

  // Map variable
  let container: HTMLElement;
  let map: Map | null = null;

  // Markers
  let mapMarker: Marker | undefined;
  let markersLoaded = false;

  /**
   * If the single map marker wasn't yet added to the map, do that now.
   */
  function ensureSingleMarkerVisible() {
    if (map !== null && mapMarker !== undefined && !markersLoaded) {
      mapMarker.addTo(map);
      markersLoaded = true;
    }
  }

  /**
   * Toggle map height.
   */
  function toggleMapSize() {
    mapMode = mapMode === 'small' ? 'large' : 'small';
    tick().then(() => map?.resize());
  }

  /**
   * Function to add markers and labels to map.
   *
   * Note: Markers don't need to be re-loaded on style change, labels do need to be re-loaded.
   */
  function addMapMarkersAndLabels(initializedMap: Map) {
    switch (mode) {
      case 'single': {
        if (mapMarker !== undefined) {
          return;
        }

        // Add marker (draggable if editable)
        const marker = new Marker({color: MARKER_COLOR, draggable: editable}).setLngLat(center);

        if (editable) {
          // Function to update coordinates from marker
          const updateCoordinatesFromMarker = () => {
            if (!editable) {
              return;
            }
            const lngLat = marker.getLngLat();
            latitude = Number(lngLat.lat.toFixed(5));
            longitude = Number(lngLat.lng.toFixed(5));
            onMarkerMove?.({lng: longitude, lat: latitude});
          };

          // Function to update marker position and coordinates
          const updateMarkerPosition = (lngLat: LngLatLike) => {
            marker.setLngLat(lngLat);
            ensureSingleMarkerVisible();
            updateCoordinatesFromMarker();
          };

          // Update coordinates on marker drag
          marker.on('dragend', updateCoordinatesFromMarker);

          // Set up double click detection, update marker and coordinates on double click (desktop)
          // or double tap (mobile)
          const doubleClickDetector = new MapDoubleClickDetector(initializedMap, (lngLat) =>
            updateMarkerPosition(lngLat),
          );
          doubleClickDetector.registerEvents();
        }

        // Update reference
        mapMarker = marker;

        // Initialize marker (if coordinates are available)
        if (!markersLoaded && (!editable || (latitude !== null && longitude !== null))) {
          ensureSingleMarkerVisible();
        }

        break;
      }
      case 'multi': {
        // Add markers
        if (!markersLoaded) {
          for (const coords of markers) {
            new Marker({color: MARKER_COLOR, scale: 0.8}).setLngLat(coords).addTo(initializedMap);
          }
        }

        // Add marker labels
        initializedMap.addSource('locations', {
          type: 'geojson',
          data: {
            type: 'FeatureCollection',
            features: markers.map((coords) => ({
              type: 'Feature',
              geometry: {type: 'Point', coordinates: [coords.lon, coords.lat]},
              properties: {
                title: coords.name,
              },
            })),
          },
        });
        initializedMap.addLayer({
          id: 'locations',
          type: 'symbol',
          source: 'locations',
          minzoom: 9,
          layout: {
            // Get the title name from the source's "title" property
            'text-field': ['get', 'title'],
            'text-font': ['Open Sans Semibold', 'Arial Unicode MS Bold'],
            'text-offset': [0, 0.25],
            'text-anchor': 'top',
            'text-size': 14,
          },
          paint: {
            'text-halo-width': 2,
            'text-halo-color': 'white',
          },
        });

        // Apply bounding box
        if (!markersLoaded) {
          if (markers.length > 0) {
            const longitudes = markers.map((coord) => coord.lon);
            const latitudes = markers.map((coord) => coord.lat);

            const minLon = Math.min(...longitudes);
            const maxLon = Math.max(...longitudes);
            const minLat = Math.min(...latitudes);
            const maxLat = Math.max(...latitudes);

            initializedMap.fitBounds(
              [
                [minLon, minLat], // SW
                [maxLon, maxLat], // NE
              ],
              {padding: 40, maxZoom: 11},
            );
          }
        }

        markersLoaded = true;

        break;
      }
      default:
        unreachable(mode);
    }
  }

  /**
   * Return the URL of the Mapbox base style for the given map type.
   */
  function baseStyleUrl(type: MapType): string {
    switch (type) {
      case 'mapbox-outdoors':
        return `mapbox://styles/mapbox/${MAPBOX_STYLE_DEFAULT}`;
      case 'mapbox-satellite':
        return `mapbox://styles/mapbox/${MAPBOX_STYLE_SATELLITE}`;
      case 'swisstopo':
      case 'swissimage':
        return `mapbox://styles/mapbox/${MAPBOX_STYLE_LIGHT}`;
      default:
        return unreachable(type);
    }
  }

  /**
   * Add the layers of the given map type on top of its base style.
   */
  function addOverlayLayers(initializedMap: Map, type: MapType) {
    switch (type) {
      case 'swisstopo':
        initializedMap.addLayer({
          id: 'swisstopo-layer',
          type: 'raster',
          source: {
            type: 'raster',
            tiles: [SWISSTOPO_WMS_BASE_URL + '&LAYERS=ch.swisstopo.pixelkarte-farbe'],
            tileSize: 256,
          },
        });
        break;
      case 'swissimage':
        initializedMap.addLayer({
          id: 'swissimage-layer',
          type: 'raster',
          source: {
            type: 'raster',
            tiles: [SWISSTOPO_WMS_BASE_URL + '&LAYERS=ch.swisstopo.swissimage'],
            tileSize: 256,
          },
        });
        break;
      case 'mapbox-outdoors':
      case 'mapbox-satellite':
        // The base style already contains everything
        break;
      default:
        unreachable(type);
    }
  }

  // Map type of the most recently requested style
  let styleMapType: MapType = mapType;

  /**
   * Update map style whenever {@link mapType} variable changes.
   */
  function updateMapType(initializedMap: Map, newMapType: MapType) {
    // No-op if type did not change
    if (newMapType === styleMapType) {
      return;
    }

    // Force-set style of the MapBox base layer. This will remove all existing styles and layers,
    // the `style.load` handler adds them again.
    initializedMap.setStyle(baseStyleUrl(newMapType), {diff: false});
    styleMapType = newMapType;
  }

  // Handle map type updates
  $: if (map !== null) {
    updateMapType(map, mapType);
  }

  // In 'single' mode, when the input value changes, update the marker
  $: reactive(() => {
    if (mode !== 'single' || !editable || mapMarker === undefined) {
      return;
    }
    const pos = {lng: longitude, lat: latitude};
    if (isValidPos(pos) === true) {
      mapMarker.setLngLat(pos);
      ensureSingleMarkerVisible();
      map?.flyTo({center: pos});
    }
  }, [latitude, longitude]);

  onMount(() => {
    // MapLibre can't locate its worker inside a Vite bundle, so point it to the bundled worker
    setWorkerUrl(workerUrl);

    // Create map
    const initializedMap = new Map({
      container,
      style: baseStyleUrl(styleMapType),
      doubleClickZoom: !editable,
      center: center,
      zoom,
      transformRequest: (url) => ({
        url: transformMapboxUrl(url, MAPBOX_ACCESS_TOKEN, window.devicePixelRatio),
      }),
    });

    // Every style (the initial one, and each one set on a map type change) needs the additional
    // layers, markers and labels. Setting a style cancels loading the previous one, so only the
    // most recently requested style fires this event.
    initializedMap.on('style.load', () => {
      addOverlayLayers(initializedMap, styleMapType);
      addMapMarkersAndLabels(initializedMap);
    });

    // Add navigation controls
    initializedMap.addControl(new NavigationControl());

    map = initializedMap;
  });
</script>

<div
  class="map"
  bind:this={container}
  style:height={mapMode === 'small' ? MAP_HEIGHT_SMALL : MAP_HEIGHT_LARGE}
>
  <button type="button" class="map-resize-button button" on:click={toggleMapSize}>
    <span class="icon">
      {#if mapMode === 'small'}
        <i class="fa-solid fa-up-right-and-down-left-from-center"></i>
      {:else}
        <i class="fa-solid fa-down-left-and-up-right-to-center"></i>
      {/if}
    </span>
  </button>
  <div class="map-style-switcher" title="Map type">
    <select bind:value={mapType}>
      <option value="mapbox-outdoors">Mapbox Outdoors</option>
      <option value="mapbox-satellite">Mapbox Satellite</option>
      <option value="swisstopo">Swisstopo</option>
      <option value="swissimage">Swissimage</option>
    </select>
  </div>
</div>

<style>
  .map {
    position: relative;
  }

  .map-style-switcher {
    position: absolute;
    top: 0;
    left: 0;
    padding: 8px;
    z-index: 9999;
  }

  .map-style-switcher select {
    font-size: 14px;
  }

  .map-resize-button {
    position: absolute;
    top: 110px;
    right: 10px;
    width: 29px;
    height: 29px;
    z-index: 9999;
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.1);
  }
</style>
