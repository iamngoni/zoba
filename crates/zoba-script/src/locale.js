//
//  Zoba
//  locale.js
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//
//  Numbers and dates written for people, which the engine leaves out. Words
//  are in English; separators and the order of a date follow the language.

(() => {
  const SYMBOLS = {
    USD: "$", EUR: "€", GBP: "£", JPY: "¥", INR: "₹", CNY: "CN¥", KRW: "₩", BRL: "R$",
    CAD: "CA$", AUD: "A$", NZD: "NZ$", MXN: "MX$", HKD: "HK$", TWD: "NT$", ILS: "₪",
    VND: "₫", PHP: "₱", XAF: "FCFA", XOF: "F\u202fCFA",
  };
  const WHOLE = ["JPY", "KRW", "VND", "XAF", "XOF", "CLP", "ISK", "UGX", "RWF"];
  const MONTHS = "January February March April May June July August September October November December".split(" ");
  const DAYS = "Sunday Monday Tuesday Wednesday Thursday Friday Saturday".split(" ");
  const UNITS = ["", "K", "M", "B", "T"];

  // The separators of thousands and of fractions.
  const separators = (locale) => {
    const [language, region] = locale.split("-");
    if (region === "CH") return ["’", "."];
    if (region === "ZA") return ["\u00a0", ","];
    if ("de es it nl pt id tr da el".split(" ").includes(language)) return [".", ","];
    if (language === "fr") return ["\u202f", ","];
    if ("sv nb no fi pl cs sk ru uk bg hu".split(" ").includes(language)) return ["\u00a0", ","];
    return [",", "."];
  };
  const localeOf = (locales) => String((Array.isArray(locales) ? locales[0] : locales) ?? "en-US");

  // These work on what is written rather than what is stored, so that 1.005
  // rounds to 1.01.
  const shifted = (size, by) => {
    const [digits, power = "0"] = String(size).split("e");
    return Number(`${digits}e${Number(power) + by}`);
  };
  const rounded = (size, digits) => shifted(Math.round(shifted(size, digits)), -digits);
  const significant = (size, count) => {
    if (size === 0) return 0;
    return rounded(size, count - 1 - Math.floor(Math.log10(size)));
  };
  const grouped = (whole, locale, separator) => {
    if (/-IN$|^hi/.test(locale) && whole.length > 3) {
      return `${whole.slice(0, -3).replace(/\B(?=(\d\d)+$)/g, separator)}${separator}${whole.slice(-3)}`;
    }
    return whole.replace(/\B(?=(\d{3})+$)/g, separator);
  };

  const number = (value, locales, options = {}) => {
    if (typeof value === "bigint") value = Number(value);
    const locale = localeOf(locales);
    const [thousand, point] = separators(locale);
    if (Number.isNaN(value)) return "NaN";
    let size = Math.abs(value);
    let unit = "";
    if (options.style === "percent") size = shifted(size, 2);
    if (options.notation === "compact" && Number.isFinite(size)) {
      let step = 0;
      const near = (by) => (by < 100 ? significant(by, 2) : Math.round(by));
      while (step < UNITS.length - 1 && near(size) >= 1000) {
        size /= 1000;
        step += 1;
      }
      unit = UNITS[step];
      if (options.maximumFractionDigits === undefined) size = near(size);
    }
    const usual = options.style === "currency" ? (WHOLE.includes(options.currency) ? 0 : 2) : 0;
    const least = options.minimumFractionDigits ?? (unit || options.notation === "compact" ? 0 : Math.min(usual, options.maximumFractionDigits ?? usual));
    const isNear = options.notation === "compact" && options.maximumFractionDigits === undefined;
    const most = options.maximumFractionDigits ?? Math.max(least, options.style === "currency" ? usual : options.style === "percent" ? 0 : 3);
    let text = "∞";
    if (Number.isFinite(size)) {
      const exact = options.maximumSignificantDigits;
      const digits = exact ? String(significant(size, exact)) : isNear ? String(size) : rounded(size, most).toFixed(most);
      let [whole, fraction = ""] = digits.split(".");
      if (!exact) fraction = fraction.replace(/0+$/, "").padEnd(least, "0");
      whole = whole.padStart(options.minimumIntegerDigits ?? 1, "0");
      if (options.useGrouping !== false && options.useGrouping !== "false") whole = grouped(whole, locale, thousand);
      text = fraction ? `${whole}${point}${fraction}` : whole;
    }
    text += unit;
    const isAfter = point === ",";
    if (options.style === "percent") text += isAfter ? "\u00a0%" : "%";
    if (options.style === "currency") {
      const code = String(options.currency ?? "USD").toUpperCase();
      const symbol = options.currencyDisplay === "code" ? code : (SYMBOLS[code] ?? code);
      const gap = /[A-Za-z]$/.test(symbol) ? "\u00a0" : "";
      text = isAfter ? `${text}\u00a0${symbol}` : `${symbol}${gap}${text}`;
    }
    if (options.style === "unit" && options.unit) text += ` ${options.unit}`;
    const isBelow = value < 0 || Object.is(value, -0);
    const isZero = !/[1-9∞]/.test(text);
    const sign = options.signDisplay ?? "auto";
    if (sign === "never") return text;
    if (isBelow && !(sign === "exceptZero" && isZero)) return `-${text}`;
    const isPlus = sign === "always" || (sign === "exceptZero" && !isZero);
    return isPlus ? `+${text}` : text;
  };

  const STYLES = {
    full: { weekday: "long", year: "numeric", month: "long", day: "numeric" },
    long: { year: "numeric", month: "long", day: "numeric" },
    medium: { year: "numeric", month: "short", day: "numeric" },
    short: { year: "2-digit", month: "numeric", day: "numeric" },
  };
  const FIELDS = ["weekday", "year", "month", "day"];
  const TIMES = ["hour", "minute", "second"];

  // Which fields have to be there, and which are added when none of them are.
  const NEEDS = {
    both: [[...FIELDS, ...TIMES], [...FIELDS, ...TIMES]],
    date: [FIELDS, FIELDS],
    time: [TIMES, TIMES],
    any: [[...FIELDS, ...TIMES], FIELDS],
  };

  const moment = (value, locales, given, usual) => {
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return "Invalid Date";
    let options = { ...given };
    if (options.dateStyle) options = { ...options, ...STYLES[options.dateStyle] };
    if (options.timeStyle) {
      options = { ...options, hour: "numeric", minute: "2-digit" };
      if (options.timeStyle !== "short") options.second = "2-digit";
    }
    const asks = (fields) => fields.some((field) => options[field] !== undefined);
    const [needed, added] = NEEDS[usual];
    if (!asks(needed)) {
      if (added.includes("day")) options = { ...options, year: "numeric", month: "numeric", day: "numeric" };
      if (added.includes("hour")) options = { ...options, hour: "numeric", minute: "2-digit", second: "2-digit" };
    }
    const isUtc = /^(utc|gmt)$/i.test(options.timeZone ?? "");
    const part = (name) => (isUtc ? date[`getUTC${name}`]() : date[`get${name}`]());
    const locale = localeOf(locales);
    const isAmerican = locale === "en" || locale === "en-US";
    const digits = (value, style) => (style === "2-digit" ? String(value).padStart(2, "0").slice(-2) : String(value));

    const words = [];
    const { weekday, year, month, day } = options;
    const dayName = weekday && (weekday === "long" ? DAYS[part("Day")] : DAYS[part("Day")].slice(0, weekday === "narrow" ? 1 : 3));
    const isWord = month !== undefined && month !== "numeric" && month !== "2-digit";
    const yearText = year && digits(part("FullYear"), year);
    const dayText = day && digits(part("Date"), day);
    if (isWord) {
      const name = MONTHS[part("Month")];
      const monthText = month === "long" ? name : name.slice(0, month === "narrow" ? 1 : 3);
      const inner = (isAmerican ? [monthText, dayText] : [dayText, monthText]).filter(Boolean).join(" ");
      words.push(yearText ? `${inner}${isAmerican && dayText ? "," : ""} ${yearText}` : inner);
    } else {
      const monthText = month && digits(part("Month") + 1, isAmerican || !(day && year) ? month : "2-digit");
      const numbers = isAmerican ? [monthText, dayText, yearText] : [day && year && month ? digits(part("Date"), "2-digit") : dayText, monthText, yearText];
      const joined = numbers.filter(Boolean).join(separators(locale)[0] === "." ? "." : "/");
      if (joined) words.push(joined);
    }
    if (dayName) {
      const isAlone = words.length > 0 && !month && !year;
      if (isAlone) words.push(dayName);
      else words.unshift(words.length > 0 ? `${dayName},` : dayName);
    }
    let text = words.join(" ");

    if (asks(TIMES)) {
      const hour = part("Hours");
      const isHalf = options.hour12 ?? (options.hourCycle ? /12|11/.test(options.hourCycle) : isAmerican);
      const pieces = [];
      if (options.hour) pieces.push(digits(isHalf ? hour % 12 || 12 : hour, isHalf ? options.hour : "2-digit"));
      if (options.minute) pieces.push(options.hour ? String(part("Minutes")).padStart(2, "0") : digits(part("Minutes"), options.minute));
      if (options.second) pieces.push(options.minute ? String(part("Seconds")).padStart(2, "0") : digits(part("Seconds"), options.second));
      const time = pieces.join(":") + (options.hour && isHalf ? ` ${hour < 12 ? "AM" : "PM"}` : "");
      text = text ? `${text}, ${time}` : time;
    }
    return text;
  };

  const define = (on, name, value) => Object.defineProperty(on, name, { value, writable: true, configurable: true });
  define(Number.prototype, "toLocaleString", function toLocaleString(locales, options) {
    return number(Number(this), locales, options);
  });
  define(BigInt.prototype, "toLocaleString", function toLocaleString(locales, options) {
    return number(Number(this), locales, options);
  });
  for (const [name, usual] of [["toLocaleString", "both"], ["toLocaleDateString", "date"], ["toLocaleTimeString", "time"]]) {
    define(Date.prototype, name, function toLocale(locales, options) {
      return moment(this, locales, options, usual);
    });
  }
  class NumberFormat {
    constructor(locales, options) {
      this.format = (value) => number(typeof value === "bigint" ? value : Number(value), locales, options);
    }
  }
  class DateTimeFormat {
    constructor(locales, options) {
      this.format = (value = new Date()) => moment(value, locales, options, "any");
    }
  }
  define(globalThis, "Intl", Object.freeze({ NumberFormat, DateTimeFormat }));
})()
