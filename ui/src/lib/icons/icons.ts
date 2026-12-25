export type SvgPrimitive =
  | { tag: 'path'; d: string; fill?: boolean }
  | { tag: 'circle'; cx: number; cy: number; r: number; fill?: boolean }
  | { tag: 'rect'; x: number; y: number; width: number; height: number; rx?: number }
  | { tag: 'line'; x1: number; y1: number; x2: number; y2: number }
  | { tag: 'polyline'; points: string };

export const ICONS = {
  // DB Objects
  server: [
    { tag: 'rect', x: 2, y: 2, width: 12, height: 5, rx: 1.5 },
    { tag: 'rect', x: 2, y: 9, width: 12, height: 5, rx: 1.5 },
    { tag: 'circle', cx: 4.5, cy: 4.5, r: 0.6, fill: true },
    { tag: 'circle', cx: 4.5, cy: 11.5, r: 0.6, fill: true },
  ],
  connection: [
    { tag: 'path', d: 'M5 11l6-6' },
    { tag: 'path', d: 'M9 3l4 4-2.5 2.5a2.8 2.8 0 0 1-4-4L9 3z' },
    { tag: 'path', d: 'M3 13l2.5-2.5' },
    { tag: 'path', d: 'M11 5l2-2' },
  ],
  folder: [
    {
      tag: 'path',
      d: 'M2 4a1 1 0 0 1 1-1h3.5l1.5 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4z',
    },
  ],
  'folder-open': [
    { tag: 'path', d: 'M2 4a1 1 0 0 1 1-1h3.2l1.3 1.5H13a1 1 0 0 1 1 1v1H4.2L2 12V4z' },
    { tag: 'path', d: 'M2 12l2-5.5h10l-1.5 5.5H2z' },
  ],
  schema: [
    { tag: 'path', d: 'M3 4.5C3 3.4 5.2 2.5 8 2.5s5 .9 5 2S10.8 6.5 8 6.5 3 5.6 3 4.5z' },
    { tag: 'path', d: 'M3 4.5v7c0 1.1 2.2 2 5 2s5-.9 5-2v-7' },
    { tag: 'path', d: 'M3 8c0 1.1 2.2 2 5 2s5-.9 5-2' },
  ],
  table: [
    { tag: 'rect', x: 2, y: 2.5, width: 12, height: 11, rx: 1.5 },
    { tag: 'line', x1: 2, y1: 6, x2: 14, y2: 6 },
    { tag: 'line', x1: 6.5, y1: 6, x2: 6.5, y2: 13.5 },
  ],
  view: [
    { tag: 'path', d: 'M1.5 8s2.5-4.5 6.5-4.5S14.5 8 14.5 8s-2.5 4.5-6.5 4.5S1.5 8 1.5 8z' },
    { tag: 'circle', cx: 8, cy: 8, r: 2 },
  ],
  procedure: [
    { tag: 'rect', x: 2.5, y: 2.5, width: 11, height: 11, rx: 1.5 },
    { tag: 'path', d: 'M6 5.5l4.5 2.5L6 10.5V5.5z' },
  ],
  function: [
    { tag: 'path', d: 'M10.5 3.5a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2' },
    { tag: 'line', x1: 5.5, y1: 7.5, x2: 10.5, y2: 7.5 },
  ],
  column: [
    { tag: 'rect', x: 5, y: 2.5, width: 6, height: 11, rx: 1 },
    { tag: 'line', x1: 5, y1: 6, x2: 11, y2: 6 },
    { tag: 'line', x1: 5, y1: 9.5, x2: 11, y2: 9.5 },
  ],
  pk: [
    { tag: 'circle', cx: 5.5, cy: 8, r: 2.5 },
    { tag: 'path', d: 'M8 8h6M11.5 8v2.5M13.5 8v2' },
  ],
  fk: [
    { tag: 'path', d: 'M6.5 9.5l3-3' },
    { tag: 'path', d: 'M8.5 4.5L10 3a2.1 2.1 0 0 1 3 3l-1.5 1.5' },
    { tag: 'path', d: 'M7.5 11.5L6 13a2.1 2.1 0 0 1-3-3l1.5-1.5' },
  ],
  index: [
    { tag: 'line', x1: 3, y1: 4, x2: 13, y2: 4 },
    { tag: 'line', x1: 3, y1: 8, x2: 10, y2: 8 },
    { tag: 'line', x1: 3, y1: 12, x2: 7, y2: 12 },
  ],
  unique: [
    { tag: 'path', d: 'M4.5 3.5v5.5a3.5 3.5 0 0 0 7 0V3.5' },
    { tag: 'line', x1: 4.5, y1: 13, x2: 11.5, y2: 13 },
  ],
  trigger: [{ tag: 'path', d: 'M9 2L4 9h4l-1 5 5-7H8l1-5z' }],
  event: [
    { tag: 'rect', x: 2.5, y: 3.5, width: 11, height: 10, rx: 1.5 },
    { tag: 'line', x1: 5.5, y1: 2, x2: 5.5, y2: 4.5 },
    { tag: 'line', x1: 10.5, y1: 2, x2: 10.5, y2: 4.5 },
    { tag: 'line', x1: 2.5, y1: 7, x2: 13.5, y2: 7 },
  ],
  user: [
    { tag: 'circle', cx: 8, cy: 5.5, r: 2.5 },
    { tag: 'path', d: 'M3 13.5c0-2.5 2.2-4 5-4s5 1.5 5 4' },
  ],
  users: [
    { tag: 'circle', cx: 6, cy: 5.5, r: 2 },
    { tag: 'path', d: 'M2 13.5c0-2.2 1.8-3.5 4-3.5s4 1.3 4 3.5' },
    { tag: 'circle', cx: 11.5, cy: 6, r: 1.7 },
    { tag: 'path', d: 'M11.5 10c1.6 0 2.8 1 2.8 3.5' },
  ],
  role: [
    { tag: 'path', d: 'M8 2l5 2v4c0 3.2-2.1 5.2-5 6-2.9-.8-5-2.8-5-6V4l5-2z' },
    { tag: 'circle', cx: 8, cy: 7.5, r: 1.5 },
  ],

  // Actions
  execute: [{ tag: 'path', d: 'M4.5 3l8.5 5-8.5 5V3z' }],
  'execute-current': [
    { tag: 'path', d: 'M3.5 3.5l6.5 4.5-6.5 4.5V3.5z' },
    { tag: 'line', x1: 12.5, y1: 3.5, x2: 12.5, y2: 12.5 },
  ],
  stop: [{ tag: 'rect', x: 3.5, y: 3.5, width: 9, height: 9, rx: 1 }],
  pause: [
    { tag: 'rect', x: 4, y: 3, width: 2.5, height: 10, rx: 0.5 },
    { tag: 'rect', x: 9.5, y: 3, width: 2.5, height: 10, rx: 0.5 },
  ],
  format: [
    { tag: 'line', x1: 2.5, y1: 4, x2: 13.5, y2: 4 },
    { tag: 'line', x1: 5.5, y1: 8, x2: 13.5, y2: 8 },
    { tag: 'line', x1: 5.5, y1: 12, x2: 11.5, y2: 12 },
  ],
  save: [
    {
      tag: 'path',
      d: 'M3 2.5h8.5L13.5 4.5V13a.5.5 0 0 1-.5.5H3a.5.5 0 0 1-.5-.5V3a.5.5 0 0 1 .5-.5z',
    },
    { tag: 'rect', x: 5, y: 2.5, width: 5, height: 3.5 },
    { tag: 'rect', x: 4.5, y: 9, width: 7, height: 4.5 },
  ],
  open: [
    { tag: 'path', d: 'M9 3h4v4' },
    { tag: 'line', x1: 7.5, y1: 8.5, x2: 13, y2: 3 },
    { tag: 'path', d: 'M12.5 9.5V13a.5.5 0 0 1-.5.5H3a.5.5 0 0 1-.5-.5V4a.5.5 0 0 1 .5-.5h3.5' },
  ],
  explain: [
    { tag: 'circle', cx: 7, cy: 7, r: 4.5 },
    { tag: 'line', x1: 10.5, y1: 10.5, x2: 14, y2: 14 },
    { tag: 'line', x1: 5.5, y1: 7, x2: 8.5, y2: 7 },
    { tag: 'line', x1: 7, y1: 5.5, x2: 7, y2: 8.5 },
  ],
  export: [
    { tag: 'path', d: 'M8 2.5v7.5' },
    { tag: 'polyline', points: '5,5.5 8,2.5 11,5.5' },
    { tag: 'path', d: 'M3 10.5v2.5h10v-2.5' },
  ],
  import: [
    { tag: 'path', d: 'M8 9.5V2.5' },
    { tag: 'polyline', points: '5,6.5 8,9.5 11,6.5' },
    { tag: 'path', d: 'M3 10.5v2.5h10v-2.5' },
  ],
  refresh: [
    { tag: 'path', d: 'M13.5 8a5.5 5.5 0 1 1-1.6-3.9' },
    { tag: 'polyline', points: '13.5,2.5 13.5,5.5 10.5,5.5' },
  ],
  filter: [{ tag: 'path', d: 'M2.5 3.5h11l-4.2 5v4l-2.6 1V8.5l-4.2-5z' }],
  pin: [
    { tag: 'path', d: 'M9.5 2.5l4 4-3 3v2.5L9 13.5l-2.5-2.5-3 3-1-1 3-3L3 7.5 4.5 6H7l2.5-3.5z' },
  ],
  unpin: [
    { tag: 'path', d: 'M9.5 2.5l4 4-3 3v2.5L9 13.5l-2.5-2.5-3 3' },
    { tag: 'line', x1: 2.5, y1: 2.5, x2: 13.5, y2: 13.5 },
  ],
  null: [
    { tag: 'circle', cx: 8, cy: 8, r: 5 },
    { tag: 'line', x1: 4.5, y1: 11.5, x2: 11.5, y2: 4.5 },
  ],
  commit: [{ tag: 'polyline', points: '3,8.5 6.5,12 13,4.5' }],
  rollback: [
    { tag: 'polyline', points: '5,4 2.5,6.5 5,9' },
    { tag: 'path', d: 'M2.5 6.5h7a3.5 3.5 0 1 1 0 7H7' },
  ],
  apply: [
    { tag: 'circle', cx: 8, cy: 8, r: 5.5 },
    { tag: 'polyline', points: '5.5,8 7.2,9.8 10.8,6.2' },
  ],
  revert: [
    { tag: 'path', d: 'M3 8a5 5 0 1 1 1.5 3.5' },
    { tag: 'polyline', points: '3,4.5 3,8 6.5,8' },
  ],
  diagram: [
    { tag: 'rect', x: 2, y: 2.5, width: 4.5, height: 3.5, rx: 0.8 },
    { tag: 'rect', x: 9.5, y: 2.5, width: 4.5, height: 3.5, rx: 0.8 },
    { tag: 'rect', x: 5.75, y: 10, width: 4.5, height: 3.5, rx: 0.8 },
    { tag: 'path', d: 'M4.25 6v2h7.5V6M8 8v2' },
  ],
  transfer: [
    { tag: 'polyline', points: '10.5,3.5 13,6 10.5,8.5' },
    { tag: 'line', x1: 3, y1: 6, x2: 13, y2: 6 },
    { tag: 'polyline', points: '5.5,7.5 3,10 5.5,12.5' },
    { tag: 'line', x1: 3, y1: 10, x2: 13, y2: 10 },
  ],
  plus: [
    { tag: 'line', x1: 8, y1: 3, x2: 8, y2: 13 },
    { tag: 'line', x1: 3, y1: 8, x2: 13, y2: 8 },
  ],
  minus: [{ tag: 'line', x1: 3, y1: 8, x2: 13, y2: 8 }],
  close: [
    { tag: 'line', x1: 4, y1: 4, x2: 12, y2: 12 },
    { tag: 'line', x1: 12, y1: 4, x2: 4, y2: 12 },
  ],
  edit: [
    { tag: 'path', d: 'M11 2.5l2.5 2.5-7.5 7.5H3.5V10L11 2.5z' },
    { tag: 'line', x1: 9.5, y1: 4, x2: 12, y2: 6.5 },
  ],
  trash: [
    { tag: 'line', x1: 2.5, y1: 4.5, x2: 13.5, y2: 4.5 },
    { tag: 'path', d: 'M6 4.5V3h4v1.5' },
    { tag: 'path', d: 'M4 4.5l.8 8.5h6.4l.8-8.5' },
  ],
  copy: [
    { tag: 'rect', x: 5.5, y: 5.5, width: 8, height: 8, rx: 1 },
    { tag: 'path', d: 'M3 10.5V3.5a1 1 0 0 1 1-1h7' },
  ],
  search: [
    { tag: 'circle', cx: 7, cy: 7, r: 4.5 },
    { tag: 'line', x1: 10.5, y1: 10.5, x2: 13.5, y2: 13.5 },
  ],
  settings: [
    { tag: 'circle', cx: 8, cy: 8, r: 2.2 },
    {
      tag: 'path',
      d: 'M8 2v1.5M8 12.5V14M2 8h1.5M12.5 8H14M3.8 3.8l1.1 1.1M11.1 11.1l1.1 1.1M12.2 3.8l-1.1 1.1M4.9 11.1l-1.1 1.1',
    },
  ],
  command: [
    {
      tag: 'path',
      d: 'M5.5 5.5a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm5 0a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm-5 5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3zm5 0a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3z',
    },
    { tag: 'rect', x: 5.5, y: 5.5, width: 5, height: 5 },
  ],
  terminal: [
    { tag: 'rect', x: 2, y: 3, width: 12, height: 10, rx: 1.5 },
    { tag: 'polyline', points: '4.5,6.5 6.5,8 4.5,9.5' },
    { tag: 'line', x1: 8, y1: 9.5, x2: 11.5, y2: 9.5 },
  ],
  code: [
    { tag: 'polyline', points: '5.5,4.5 2,8 5.5,11.5' },
    { tag: 'polyline', points: '10.5,4.5 14,8 10.5,11.5' },
    { tag: 'line', x1: 9, y1: 3.5, x2: 7, y2: 12.5 },
  ],
  history: [
    { tag: 'path', d: 'M3 8a5 5 0 1 0 1.5-3.5' },
    { tag: 'polyline', points: '3,2.5 3,5.5 6,5.5' },
    { tag: 'polyline', points: '8,5.5 8,8.5 10,9.5' },
  ],
  bookmark: [{ tag: 'path', d: 'M4 2.5h8v11l-4-2.8-4 2.8v-11z' }],
  download: [
    { tag: 'line', x1: 8, y1: 2.5, x2: 8, y2: 10 },
    { tag: 'polyline', points: '5,7 8,10 11,7' },
    { tag: 'line', x1: 3, y1: 13, x2: 13, y2: 13 },
  ],
  upload: [
    { tag: 'line', x1: 8, y1: 10, x2: 8, y2: 2.5 },
    { tag: 'polyline', points: '5,5.5 8,2.5 11,5.5' },
    { tag: 'line', x1: 3, y1: 13, x2: 13, y2: 13 },
  ],
  lock: [
    { tag: 'rect', x: 3.5, y: 7, width: 9, height: 6.5, rx: 1 },
    { tag: 'path', d: 'M5.5 7V5a2.5 2.5 0 0 1 5 0v2' },
  ],
  unlock: [
    { tag: 'rect', x: 3.5, y: 7, width: 9, height: 6.5, rx: 1 },
    { tag: 'path', d: 'M5.5 7V5a2.5 2.5 0 0 1 4.8-1' },
  ],
  eye: [
    { tag: 'path', d: 'M1.5 8s2.5-4.5 6.5-4.5S14.5 8 14.5 8s-2.5 4.5-6.5 4.5S1.5 8 1.5 8z' },
    { tag: 'circle', cx: 8, cy: 8, r: 1.8 },
  ],
  'eye-off': [
    { tag: 'path', d: 'M2.5 2.5l11 11' },
    { tag: 'path', d: 'M4.5 4.5C2.7 5.8 1.5 8 1.5 8s2.5 4.5 6.5 4.5c1.3 0 2.5-.4 3.5-1' },
    { tag: 'path', d: 'M7 3.6c.3 0 .7-.1 1-.1 4 0 6.5 4.5 6.5 4.5s-.7 1.3-1.8 2.4' },
  ],
  'chevron-right': [{ tag: 'polyline', points: '6,3.5 10.5,8 6,12.5' }],
  'chevron-down': [{ tag: 'polyline', points: '3.5,6 8,10.5 12.5,6' }],
  'chevron-left': [{ tag: 'polyline', points: '10,3.5 5.5,8 10,12.5' }],
  'chevron-up': [{ tag: 'polyline', points: '3.5,10 8,5.5 12.5,10' }],
  'panel-left': [
    { tag: 'rect', x: 2, y: 2.5, width: 12, height: 11, rx: 1.5 },
    { tag: 'line', x1: 6, y1: 2.5, x2: 6, y2: 13.5 },
  ],
  'panel-bottom': [
    { tag: 'rect', x: 2, y: 2.5, width: 12, height: 11, rx: 1.5 },
    { tag: 'line', x1: 2, y1: 9.5, x2: 14, y2: 9.5 },
  ],
  palette: [
    { tag: 'circle', cx: 8, cy: 8, r: 5.5 },
    { tag: 'circle', cx: 6, cy: 6.5, r: 0.7, fill: true },
    { tag: 'circle', cx: 9.5, cy: 6, r: 0.7, fill: true },
    { tag: 'circle', cx: 10.5, cy: 9.5, r: 0.7, fill: true },
  ],
  globe: [
    { tag: 'circle', cx: 8, cy: 8, r: 5.5 },
    { tag: 'line', x1: 2.5, y1: 8, x2: 13.5, y2: 8 },
    { tag: 'path', d: 'M8 2.5c1.8 2 1.8 9 0 11M8 2.5c-1.8 2-1.8 9 0 11' },
  ],
  keyboard: [
    { tag: 'rect', x: 2, y: 4, width: 12, height: 8, rx: 1.2 },
    { tag: 'line', x1: 4.5, y1: 6.5, x2: 5.5, y2: 6.5 },
    { tag: 'line', x1: 7.5, y1: 6.5, x2: 8.5, y2: 6.5 },
    { tag: 'line', x1: 10.5, y1: 6.5, x2: 11.5, y2: 6.5 },
    { tag: 'line', x1: 5, y1: 9.5, x2: 11, y2: 9.5 },
  ],
  file: [
    {
      tag: 'path',
      d: 'M4 2.5h5.5L12.5 5.5V13a.5.5 0 0 1-.5.5H4a.5.5 0 0 1-.5-.5V3a.5.5 0 0 1 .5-.5z',
    },
    { tag: 'polyline', points: '9.5,2.5 9.5,5.5 12.5,5.5' },
  ],
  'file-sql': [
    {
      tag: 'path',
      d: 'M4 2.5h5.5L12.5 5.5V13a.5.5 0 0 1-.5.5H4a.5.5 0 0 1-.5-.5V3a.5.5 0 0 1 .5-.5z',
    },
    { tag: 'line', x1: 5.5, y1: 8, x2: 10.5, y2: 8 },
    { tag: 'line', x1: 5.5, y1: 10.5, x2: 9, y2: 10.5 },
  ],
  home: [
    { tag: 'path', d: 'M2.5 7.5L8 2.5l5.5 5v6a.5.5 0 0 1-.5.5H3a.5.5 0 0 1-.5-.5v-6z' },
    { tag: 'path', d: 'M6.5 14v-4h3v4' },
  ],
  spark: [{ tag: 'path', d: 'M8 2l1.6 4.4L14 8l-4.4 1.6L8 14l-1.6-4.4L2 8l4.4-1.6L8 2z' }],
  grid: [
    { tag: 'rect', x: 2.5, y: 2.5, width: 4.5, height: 4.5, rx: 0.8 },
    { tag: 'rect', x: 9, y: 2.5, width: 4.5, height: 4.5, rx: 0.8 },
    { tag: 'rect', x: 2.5, y: 9, width: 4.5, height: 4.5, rx: 0.8 },
    { tag: 'rect', x: 9, y: 9, width: 4.5, height: 4.5, rx: 0.8 },
  ],
  list: [
    { tag: 'line', x1: 5, y1: 4, x2: 13.5, y2: 4 },
    { tag: 'line', x1: 5, y1: 8, x2: 13.5, y2: 8 },
    { tag: 'line', x1: 5, y1: 12, x2: 13.5, y2: 12 },
    { tag: 'circle', cx: 2.8, cy: 4, r: 0.6, fill: true },
    { tag: 'circle', cx: 2.8, cy: 8, r: 0.6, fill: true },
    { tag: 'circle', cx: 2.8, cy: 12, r: 0.6, fill: true },
  ],
  'more-horizontal': [
    { tag: 'circle', cx: 3.5, cy: 8, r: 1, fill: true },
    { tag: 'circle', cx: 8, cy: 8, r: 1, fill: true },
    { tag: 'circle', cx: 12.5, cy: 8, r: 1, fill: true },
  ],
  check: [{ tag: 'polyline', points: '3.5,8.5 6.5,11.5 12.5,4.5' }],

  // Status
  success: [
    { tag: 'circle', cx: 8, cy: 8, r: 5.5 },
    { tag: 'polyline', points: '5.5,8.2 7.2,10 10.8,6' },
  ],
  error: [
    { tag: 'circle', cx: 8, cy: 8, r: 5.5 },
    { tag: 'line', x1: 5.8, y1: 5.8, x2: 10.2, y2: 10.2 },
    { tag: 'line', x1: 10.2, y1: 5.8, x2: 5.8, y2: 10.2 },
  ],
  warning: [
    { tag: 'path', d: 'M8 2.5L14 13H2L8 2.5z' },
    { tag: 'line', x1: 8, y1: 6.5, x2: 8, y2: 9.5 },
    { tag: 'circle', cx: 8, cy: 11.3, r: 0.6, fill: true },
  ],
  info: [
    { tag: 'circle', cx: 8, cy: 8, r: 5.5 },
    { tag: 'line', x1: 8, y1: 7.5, x2: 8, y2: 11 },
    { tag: 'circle', cx: 8, cy: 5.2, r: 0.6, fill: true },
  ],
  loading: [{ tag: 'path', d: 'M8 2.5A5.5 5.5 0 1 1 2.5 8' }],
  shield: [{ tag: 'path', d: 'M8 2l5 2v4c0 3.2-2.1 5.2-5 6-2.9-.8-5-2.8-5-6V4l5-2z' }],
  zap: [{ tag: 'path', d: 'M9 2L4 9h4l-1 5 5-7H8l1-5z' }],
} as const satisfies Record<string, readonly SvgPrimitive[]>;

export type IconName = keyof typeof ICONS;

export const ALL_ICON_NAMES = Object.keys(ICONS) as IconName[];
