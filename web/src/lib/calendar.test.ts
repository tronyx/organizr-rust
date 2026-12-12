import { beforeAll, describe, expect, it } from 'vitest';

import {
  addDays,
  type CalendarEvent,
  dayOf,
  eventsByDay,
  eventTime,
  longDay,
  monthGrid,
  monthName,
  moveMonth,
  rangeTitle,
  shortDay,
  shownEvents,
  stateClass,
  stateOf,
  viewOf,
  weekDays,
  weekOf,
} from './calendar';
import { loadLocale } from './calendarLocales';

function event(id: string, start: string, kind = 'tv', state = 'text-success'): CalendarEvent {
  return {
    id,
    title: id,
    start,
    imagetypeFilter: kind,
    downloadFilter: state,
    details: {
      topTitle: id,
      bottomTitle: '',
      overview: '',
      runtime: 45,
      image: '',
      ratings: 8,
      genres: [],
      href: '',
      showLink: false,
    },
  };
}

describe('monthGrid', () => {
  it('fills the weeks of a month with the days around it', () => {
    // November 2026 starts on a Sunday.
    const weeks = monthGrid(2026, 11, 1);

    expect(weeks).toHaveLength(6);
    expect(weeks.every((week) => week.length === 7)).toBe(true);
    expect(weeks[0]?.[0]).toEqual({ day: '2026-10-26', number: 26, inMonth: false });
    expect(weeks[0]?.[6]).toEqual({ day: '2026-11-01', number: 1, inMonth: true });
    expect(weeks[5]?.[0]).toEqual({ day: '2026-11-30', number: 30, inMonth: true });
    expect(weeks[5]?.[6]).toEqual({ day: '2026-12-06', number: 6, inMonth: false });
  });

  it('starts the week on the day of the settings', () => {
    const weeks = monthGrid(2026, 11, 0);

    expect(weeks).toHaveLength(5);
    expect(weeks[0]?.[0]?.day).toBe('2026-11-01');
    expect(weeks[4]?.[6]?.day).toBe('2026-12-05');
    expect(weekDays(0)[0]).toBe('Sun');
    expect(weekDays(1)).toEqual(['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']);
  });

  it('has four weeks for a February that fits', () => {
    // February 2027 starts on a Monday and has 28 days.
    expect(monthGrid(2027, 2, 1)).toHaveLength(4);
  });
});

describe('months', () => {
  it('moves over the end of a year', () => {
    expect(moveMonth(2026, 12, 1)).toEqual({ year: 2027, month: 1 });
    expect(moveMonth(2026, 1, -1)).toEqual({ year: 2025, month: 12 });
    expect(monthName(2026, 11)).toBe('November 2026');
    expect(longDay('2026-11-20')).toBe('Friday, November 20, 2026');
  });
});

describe('events', () => {
  it('have the day of their start, and a day without a time is that day', () => {
    expect(dayOf('2026-11-20')).toBe('2026-11-20');
    expect(eventTime('2026-11-20')).toBeNull();
    // Noon in UTC is the same day in the time zones that tests run in.
    expect(dayOf('2026-11-20T12:00:00Z')).toBe('2026-11-20');
    expect(eventTime('2026-11-20T12:00:00Z', 'HH:mm')).toMatch(/^\d\d:\d\d$/);
    expect(dayOf('soon')).toBe('soon');
  });

  it('are grouped by day, in the order of their start', () => {
    const byDay = eventsByDay([
      event('late', '2026-11-20T12:30:00Z'),
      event('film', '2026-11-21'),
      event('early', '2026-11-20T12:00:00Z'),
    ]);

    expect([...byDay.keys()]).toEqual(['2026-11-20', '2026-11-21']);
    expect(byDay.get('2026-11-20')?.map((one) => one.id)).toEqual(['early', 'late']);
  });

  it('are left out when their kind or their state is switched off', () => {
    const events = [
      event('a', '2026-11-20', 'tv', 'text-success'),
      event('b', '2026-11-20', 'film', 'text-danger'),
      event('c', '2026-11-20', 'music', 'text-success'),
    ];

    const shown = shownEvents(events, new Set(['music']), new Set(['text-danger']));

    expect(shown.map((one) => one.id)).toEqual(['a']);
  });

  it('have a word for their state', () => {
    expect(stateOf(event('a', '2026-11-20', 'tv', 'text-danger')).word).toBe('Missing');
    expect(stateOf(event('a', '2026-11-20', 'tv', 'text-new')).word).toBe('text-new');
  });
});

describe('weeks and days', () => {
  it('have the seven days around a day, from the first day of the settings', () => {
    expect(weekOf('2026-11-20', 0)).toEqual([
      '2026-11-15',
      '2026-11-16',
      '2026-11-17',
      '2026-11-18',
      '2026-11-19',
      '2026-11-20',
      '2026-11-21',
    ]);
    expect(weekOf('2026-11-20', 1)[0]).toBe('2026-11-16');
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
    expect(addDays('2026-03-01', -1)).toBe('2026-02-28');
  });

  it('have the titles of PHP Organizr', () => {
    expect(shortDay('2026-11-15')).toBe('Sun 11/15');
    expect(rangeTitle('2026-11-15', '2026-11-21')).toBe('Nov 15 – 21, 2026');
    expect(rangeTitle('2026-11-29', '2026-12-05')).toBe('Nov 29 – Dec 5, 2026');
    expect(rangeTitle('2026-12-27', '2027-01-02')).toBe('Dec 27, 2026 – Jan 2, 2027');
    expect(rangeTitle('2026-11-20', '2026-11-20')).toBe('Nov 20, 2026');
  });

  it('name the view of each setting, and the month for an unknown one', () => {
    expect(viewOf('basicWeek')).toBe('week');
    expect(viewOf('basicDay')).toBe('day');
    expect(viewOf('list')).toBe('list');
    expect(viewOf('month')).toBe('month');
    expect(viewOf('agendaWeek')).toBe('month');
  });

  it('show a time in each format that the settings offer, as PHP Organizr does', () => {
    const at = (hour: number, minute: number, format?: string) =>
      eventTime(new Date(2026, 10, 20, hour, minute).toISOString(), format);
    // The default, h(:mm)t: the minutes only when there are some, and "a" or "p".
    expect(at(18, 0)).toBe('6p');
    expect(at(18, 30)).toBe('6:30p');
    expect(at(0, 0)).toBe('12a');
    expect(at(8, 5)).toBe('8:05a');
    expect(at(18, 0, 'h:mmt')).toBe('6:00p');
    expect(at(18, 0, 'h(:mm)a')).toBe('6pm');
    expect(at(18, 0, 'h:mma')).toBe('6:00pm');
    expect(at(18, 0, 'h:mm')).toBe('6:00');
    expect(at(18, 0, 'H(:mm)')).toBe('18');
    expect(at(18, 30, 'H(:mm)')).toBe('18:30');
    expect(at(18, 0, 'H:mm')).toBe('18:00');
    // An empty setting is the default.
    expect(at(18, 0, '')).toBe('6p');
    expect(eventTime('2026-11-20', 'H:mm')).toBeNull();
  });
});

describe('another language', () => {
  beforeAll(async () => {
    expect(await loadLocale('de')).toBe('de');
    expect(await loadLocale('FR')).toBe('fr');
    expect(await loadLocale('ko')).toBe('ko');
  });

  it('names the days and the months in the language of the settings', () => {
    expect(weekDays(1, 'de')).toEqual(['Mo.', 'Di.', 'Mi.', 'Do.', 'Fr.', 'Sa.', 'So.']);
    expect(monthName(2026, 11, 'fr')).toBe('novembre 2026');
    expect(longDay('2026-11-20', 'de')).toBe('Freitag, 20. November 2026');
  });

  it('has the titles of the week and the day in the forms of the language', () => {
    expect(shortDay('2026-11-15', 'de')).toBe('So. 15.11');
    expect(rangeTitle('2026-11-15', '2026-11-21', 'de')).toBe('15. Nov. – 21. Nov. 2026');
    expect(rangeTitle('2026-12-27', '2027-01-02', 'de')).toBe('27. Dez. 2026 – 2. Jan. 2027');
    expect(rangeTitle('2026-11-20', '2026-11-20', 'de')).toBe('20. Nov. 2026');
  });

  it('writes "a" and "p" with the words of the language', () => {
    const evening = new Date(2026, 10, 20, 18, 0).toISOString();
    expect(eventTime(evening, 'H:mm', 'de')).toBe('18:00');
    expect(eventTime(evening, 'h(:mm)a', 'ko')).toBe('6오후');
    // Without words of its own, a language has those of English.
    expect(eventTime(evening, 'h(:mm)a', 'fr')).toBe('6pm');
  });

  it('keeps morning and evening distinct in the default format', async () => {
    const morning = new Date(2026, 10, 20, 6).toISOString();
    const evening = new Date(2026, 10, 20, 18).toISOString();
    await loadLocale('ja');
    expect(eventTime(morning, undefined, 'ja')).toBe('6午前');
    expect(eventTime(evening, undefined, 'ja')).toBe('6午後');
    expect(eventTime(morning, undefined, 'ko')).toBe('6오전');
    expect(eventTime(evening, undefined, 'ko')).toBe('6오후');
  });

  it('removes the punctuation and words attached to an omitted year', async () => {
    for (const locale of ['es', 'pt-br', 'en-ca', 'ja']) await loadLocale(locale);
    const week = (locale: string) => rangeTitle('2026-12-11', '2026-12-17', locale);
    expect(week('es')).toBe('11 de dic – 17 de dic de 2026');
    expect(week('pt-br')).toBe('11 de dez – 17 de dez de 2026');
    expect(week('en-ca')).toBe('Dec 11 – Dec 17, 2026');
    expect(week('ja')).toBe('12月11日 – 2026年12月17日');
  });

  it('uses English for a locale that PHP Organizr does not offer', async () => {
    expect(await loadLocale('xx')).toBe('en');
    expect(await loadLocale('')).toBe('en');
    expect(await loadLocale('constructor')).toBe('en');
  });
});

describe('stateClass', () => {
  it('gives each state its own class, which custom CSS aims at', () => {
    const of = (kind: string, state: string) => stateClass(event('a', '2026-11-22', kind, state));
    expect(of('tv', 'text-success')).toBe('org-event-downloaded');
    expect(of('tv', 'text-info')).toBe('org-event-unreleased');
    expect(of('tv', 'text-danger')).toBe('org-event-missing');
    expect(of('tv', 'text-primary animated flash')).toBe('org-event-premiere');
    expect(of('tv', 'text-dark')).toBe('org-event-unmonitored');
    expect(of('ical', 'ical-upcoming')).toBe('org-event-upcoming');
    expect(of('ical', 'ical-over')).toBe('org-event-over');
    expect(of('tv', 'something-new')).toBe('org-event-unmonitored');
  });
});
