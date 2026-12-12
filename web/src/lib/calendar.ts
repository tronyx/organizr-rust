// The calendar of the homepage: its events, and the days of a month.

import { dayjs } from './calendarLocales';

/** One event, as `GET homepage/calendar` describes it. */
export interface CalendarEvent {
  id: string;
  title: string;
  /**
   * A day (`2026-11-20`) or a moment (`2026-11-20T20:00:00Z`). A moment without a time
   * zone (`2026-11-20 20:00:00`) is a time of the browser.
   */
  start: string;
  /** For an event of a calendar in the iCal format: its end, a day or a moment. */
  end?: string;
  /** `tv`, `film`, `music` or `ical`. */
  imagetypeFilter: string;
  /**
   * The state of the download, as a class name of the PHP interface. For an event of a
   * calendar in the iCal format: `ical-upcoming` or `ical-over`.
   */
  downloadFilter: string;
  /** For a film: which releases are on this day. */
  releaseType?: string[];
  details: {
    topTitle: string;
    bottomTitle: string;
    overview: string | null;
    runtime: number | string | null;
    image: string;
    ratings: number | string | null;
    /** A list. SickRage sends an empty text. */
    genres: string[] | string | null;
    /** The link of the event. SickRage and CouchPotato send none. */
    href?: string;
    showLink?: boolean;
    videoQuality?: string | null;
    status?: string | null;
  };
}

/** How the calendar shows, from the settings of the install. */
export interface CalendarOptions {
  /** The view at the start: `month`, `basicWeek`, `basicDay` or `list`. */
  defaultView: string;
  /** The first day of a week: 0 for Sunday, 1 for Monday. */
  firstDay: number;
  /** The largest number of events that a day of the month view shows. */
  limit: number;
  /** The language of the names of days and months: a locale of `calendarLocale`. */
  locale: string;
  /** The form of the time of an event: a format of `calendarTimeFormat`. */
  timeFormat: string;
}

/** The form of the time of an event that PHP Organizr starts with: "6p", "6:30p". */
export const DEFAULT_TIME_FORMAT = 'h(:mm)t';

/** The kinds of events, with the word and the icon of each one. */
export const KINDS: Record<string, { word: string; icon: string }> = {
  tv: { word: 'Series', icon: 'fontawesome::tv' },
  film: { word: 'Films', icon: 'fontawesome::film' },
  music: { word: 'Music', icon: 'fontawesome::music' },
  ical: { word: 'Calendar events', icon: 'fontawesome::calendar' },
};

/** The states of a download, with the word and the color of each one. */
export const STATES: Record<string, { word: string; badge: string }> = {
  'text-success': { word: 'Downloaded', badge: 'badge-success' },
  'text-info': { word: 'Not released yet', badge: 'badge-info' },
  'text-danger': { word: 'Missing', badge: 'badge-error' },
  'text-primary animated flash': { word: 'Premiere', badge: 'badge-primary' },
  'text-dark': { word: 'Not monitored', badge: 'badge-neutral' },
  'ical-upcoming': { word: 'Upcoming', badge: 'badge-info' },
  'ical-over': { word: 'Over', badge: 'badge-neutral' },
};

/** An event of a calendar in the iCal format, as `GET homepage/calendar` describes it. */
export interface IcalEvent {
  title: string;
  /** A day or a moment. */
  start: string;
  end?: string;
  /** `bg-info` for an event that is not over, and `bg-success` for one that is. */
  bgColor?: string;
}

/** What `GET homepage/calendar` answers. */
export interface CalendarAnswer {
  /** The episodes, films and albums of the applications. */
  events?: CalendarEvent[] | null;
  /** The events of the iCal addresses, or `false` for a person who does not get them. */
  ical?: IcalEvent[] | false | null;
}

/** Every event of an answer, with the events of the iCal addresses in the form of the others. */
export function allEvents(answer: CalendarAnswer | null): CalendarEvent[] {
  if (!answer) {
    return [];
  }
  const ical = Array.isArray(answer.ical) ? answer.ical : [];
  return [
    ...(answer.events ?? []),
    ...ical.map((one, place) => ({
      id: `ical-${place}`,
      title: one.title,
      start: one.start,
      end: one.end,
      imagetypeFilter: 'ical',
      downloadFilter: one.bgColor === 'bg-info' ? 'ical-upcoming' : 'ical-over',
      details: {
        topTitle: one.title,
        bottomTitle: '',
        overview: null,
        runtime: null,
        image: '',
        ratings: null,
        genres: null,
      },
    })),
  ];
}

/** The genres of an event, as a list. */
export function genresOf(event: CalendarEvent): string[] {
  const genres = event.details.genres;
  return Array.isArray(genres) ? genres : [];
}

/** Whether a start names a time of day. */
function hasTime(start: string): boolean {
  return /[T ]\d{1,2}:\d{2}/.test(start);
}

/** The moment of a start, or nothing for a text that is none. */
function momentOf(start: string): Date | null {
  // SickRage writes a space between the day and the time.
  const moment = new Date(start.replace(' ', 'T'));
  return Number.isNaN(moment.getTime()) ? null : moment;
}

/** The state of an event. An unknown one shows as it came. */
export function stateOf(event: CalendarEvent): { word: string; badge: string } {
  return STATES[event.downloadFilter] ?? { word: event.downloadFilter, badge: 'badge-ghost' };
}

function pad(number: number): string {
  return String(number).padStart(2, '0');
}

/** A day as text: `2026-11-20`. `month` counts from 1. */
export function dayText(year: number, month: number, day: number): string {
  return `${year}-${pad(month)}-${pad(day)}`;
}

/**
 * The day of an event in the time zone of the browser. A start without a time is that
 * day everywhere.
 */
export function dayOf(start: string): string {
  if (/^\d{4}-\d{2}-\d{2}$/.test(start)) {
    return start;
  }
  const moment = momentOf(start);
  if (!moment) {
    return start.slice(0, 10);
  }
  return dayText(moment.getFullYear(), moment.getMonth() + 1, moment.getDate());
}

/**
 * The time of an event in the time zone of the browser, in a format of the setting
 * `calendarTimeFormat`, or nothing for a start without a time. The format is that of
 * PHP Organizr's calendar: of moment.js, with `(:mm)` for minutes that show only when
 * there are some, and `t` (`T`) for a short day period: "6p", "6:30p".
 */
export function eventTime(
  start: string,
  format: string = DEFAULT_TIME_FORMAT,
  locale = 'en',
): string | null {
  const moment = hasTime(start) ? momentOf(start) : null;
  if (!moment) {
    return null;
  }
  const time = dayjs(moment).locale(locale);
  // Only abbreviate AM/PM. For example, 午前 and 午後 share their first character.
  const period = (token: string) => {
    const label = time.format(token === 't' ? 'a' : 'A');
    return `[${/^[ap]m$/i.test(label) ? label.charAt(0) : label}]`;
  };
  const pattern = (format.trim() || DEFAULT_TIME_FORMAT)
    .replace(/\(([^)]*)\)/g, (_, inside: string) => (moment.getMinutes() === 0 ? '' : inside))
    .replace(/[tT]/g, period);
  return time.format(pattern);
}

/** Today, as a day of the time zone of the browser. `now` is in milliseconds. */
export function today(now: number = Date.now()): string {
  const moment = new Date(now);
  return dayText(moment.getFullYear(), moment.getMonth() + 1, moment.getDate());
}

/** One day of the month view. */
export interface GridDay {
  /** The day as text. */
  day: string;
  /** The number of the day in its month. */
  number: number;
  /** Whether the day belongs to the month that the view shows. */
  inMonth: boolean;
}

/**
 * The weeks of a month, each with seven days. The first and the last week are filled
 * with days of the months around. `month` counts from 1, and `firstDay` is 0 for a
 * week that starts on Sunday.
 */
export function monthGrid(year: number, month: number, firstDay: number): GridDay[][] {
  const first = new Date(year, month - 1, 1);
  const before = (first.getDay() - (firstDay % 7) + 7) % 7;
  const days = new Date(year, month, 0).getDate();
  const weeks: GridDay[][] = [];
  for (let offset = -before; offset < days; offset += 7) {
    const week: GridDay[] = [];
    for (let place = 0; place < 7; place += 1) {
      const date = new Date(year, month - 1, 1 + offset + place);
      week.push({
        day: dayText(date.getFullYear(), date.getMonth() + 1, date.getDate()),
        number: date.getDate(),
        inMonth: date.getMonth() === month - 1,
      });
    }
    weeks.push(week);
  }
  return weeks;
}

/** The short names of the days of a week that starts on `firstDay`, in a language. */
export function weekDays(firstDay: number, locale = 'en'): string[] {
  // 2026-11-15 is a Sunday.
  return Array.from({ length: 7 }, (_, place) =>
    dayjs(new Date(2026, 10, 15 + ((place + firstDay) % 7)))
      .locale(locale)
      .format('ddd'),
  );
}

/** The name of a month with its year: "November 2026". `month` counts from 1. */
export function monthName(year: number, month: number, locale = 'en'): string {
  return dayjs(new Date(year, month - 1, 1))
    .locale(locale)
    .format('MMMM YYYY');
}

/** The month before or after: `step` is -1 or 1. */
export function moveMonth(
  year: number,
  month: number,
  step: number,
): { year: number; month: number } {
  const moved = new Date(year, month - 1 + step, 1);
  return { year: moved.getFullYear(), month: moved.getMonth() + 1 };
}

/** The events of each day, in the order of their start. */
export function eventsByDay(events: CalendarEvent[]): Map<string, CalendarEvent[]> {
  const sorted = [...events].sort((a, b) => a.start.localeCompare(b.start));
  const byDay = new Map<string, CalendarEvent[]>();
  for (const event of sorted) {
    const day = dayOf(event.start);
    const list = byDay.get(day);
    if (list) {
      list.push(event);
    } else {
      byDay.set(day, [event]);
    }
  }
  return byDay;
}

/** The events of the kinds and the states that are not switched off. */
export function shownEvents(
  events: CalendarEvent[],
  hiddenKinds: ReadonlySet<string>,
  hiddenStates: ReadonlySet<string>,
): CalendarEvent[] {
  return events.filter(
    (event) => !hiddenKinds.has(event.imagetypeFilter) && !hiddenStates.has(event.downloadFilter),
  );
}

/** A day as people read it: "Friday, November 20, 2026". */
export function longDay(day: string, locale = 'en'): string {
  const [year, month, number] = day.split('-').map(Number);
  if (!year || !month || !number) {
    return day;
  }
  return dayjs(new Date(year, month - 1, number))
    .locale(locale)
    .format('dddd, LL');
}

/** The view of the calendar. The settings name them as PHP Organizr does. */
export type CalendarView = 'month' | 'week' | 'day' | 'list';

/** The view that a setting names: `month`, `basicWeek`, `basicDay` or `list`. */
export function viewOf(setting: string): CalendarView {
  const views: Record<string, CalendarView> = {
    month: 'month',
    basicWeek: 'week',
    basicDay: 'day',
    list: 'list',
  };
  return views[setting] ?? 'month';
}

function dateOf(day: string): Date {
  const [year, month, number] = day.split('-').map(Number);
  return new Date(year ?? 1970, (month ?? 1) - 1, number ?? 1);
}

/** The day that is `days` days after a day, or before it for a number below zero. */
export function addDays(day: string, days: number): string {
  const date = dateOf(day);
  date.setDate(date.getDate() + days);
  return dayText(date.getFullYear(), date.getMonth() + 1, date.getDate());
}

/** The seven days of the week that holds a day. The week starts on `firstDay`. */
export function weekOf(day: string, firstDay: number): string[] {
  const before = (dateOf(day).getDay() - (firstDay % 7) + 7) % 7;
  return Array.from({ length: 7 }, (_, place) => addDays(day, place - before));
}

/** A format of a locale, such as `L` or `ll`. */
function formatOf(locale: string, key: 'L' | 'll'): string {
  const formats = (dayjs.Ls[locale]?.formats ?? {}) as Record<string, string | undefined>;
  if (key === 'll') {
    return formats.ll ?? formats.LL?.replace('MMMM', 'MMM') ?? 'MMM D, YYYY';
  }
  return formats.L ?? 'MM/DD/YYYY';
}

/** A format without its year, as PHP Organizr's calendar takes it off: `D. MMM`. */
function withoutYear(format: string): string {
  // Drop the year's separators and literal words too (e.g. "D [de] MMM [de] YYYY").
  return format
    .replace(/^Y+[^MD]*/, '')
    .replace(/(?:\s*\[[^\]]+\])?[,./\s-]*Y+.*$/, '')
    .trim();
}

/** The head of a column of the week view: "Sun 11/15", or "So. 15.11." in German. */
export function shortDay(day: string, locale = 'en'): string {
  const date = dayjs(dateOf(day)).locale(locale);
  const format = locale === 'en' ? 'M/D' : withoutYear(formatOf(locale, 'L'));
  return date.format(`ddd ${format}`);
}

/**
 * The title of a week or of a day: "Nov 15 – 21, 2026", or "Nov 20, 2026" for one day.
 * Other languages have the short day of the locale: "15. Nov. – 21. Nov. 2026".
 */
export function rangeTitle(first: string, last: string, locale = 'en'): string {
  const from = dayjs(dateOf(first)).locale(locale);
  const to = dayjs(dateOf(last)).locale(locale);
  if (locale !== 'en') {
    const long = formatOf(locale, 'll');
    if (first === last) {
      return from.format(long);
    }
    const start = from.year() === to.year() ? withoutYear(long) : long;
    return `${from.format(start)} – ${to.format(long)}`;
  }
  if (first === last) {
    return from.format('MMM D, YYYY');
  }
  if (from.year() !== to.year()) {
    return `${from.format('MMM D, YYYY')} – ${to.format('MMM D, YYYY')}`;
  }
  const end = from.month() === to.month() ? to.format('D') : to.format('MMM D');
  return `${from.format('MMM D')} – ${end}, ${to.year()}`;
}

/** The class of each state of an event, which colors its title, its icon and its time. */
const STATE_CLASSES: Record<string, string> = {
  'text-success': 'org-event-downloaded',
  'text-info': 'org-event-unreleased',
  'text-danger': 'org-event-missing',
  'text-primary': 'org-event-premiere',
  'text-dark': 'org-event-unmonitored',
  'ical-upcoming': 'org-event-upcoming',
  'ical-over': 'org-event-over',
};

/**
 * The class of the state of an event: `org-event-downloaded`, `org-event-unreleased`,
 * `org-event-missing`, `org-event-premiere`, `org-event-unmonitored`, `org-event-upcoming`
 * or `org-event-over`. The documentation of custom CSS names them.
 */
export function stateClass(event: CalendarEvent): string {
  const first = event.downloadFilter.split(' ')[0] ?? '';
  return STATE_CLASSES[first] ?? STATE_CLASSES[event.downloadFilter] ?? 'org-event-unmonitored';
}
