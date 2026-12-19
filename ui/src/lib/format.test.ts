import { expect, test } from "vitest";
import { formatAge, formatChange, formatTime, ordinal, parseTime, splitLinks } from "./format";

test("formats times like a stopwatch", () => {
  expect(formatTime(0)).toBe("0:00:00");
  expect(formatTime(6_984_836)).toBe("1:56:24");
  expect(formatTime(6_984_999, true)).toBe("1:56:24.9");
  expect(formatTime(100 * 3_600_000)).toBe("100:00:00");
});

test("reads typed times", () => {
  expect(parseTime("1:56:24")).toBe(6_984_000);
  expect(parseTime(" 56:24.8 ")).toBe(3_384_800);
  for (const bad of ["", "90", "1:2:3", "1:60:00", "1:00:60", "0:00:00", "-1:00:00", "1h"]) {
    expect(parseTime(bad), bad).toBeUndefined();
  }
});

test("formats ages", () => {
  const day = 86_400_000;
  expect(formatAge(0, day / 2)).toBe("today");
  expect(formatAge(0, day)).toBe("yesterday");
  expect(formatAge(0, 10 * day)).toBe("10 days ago");
  expect(formatAge(0, 100 * day)).toBe("3 months ago");
  expect(formatAge(0, 800 * day)).toBe("2 years ago");
});

test("formats score changes", () => {
  expect(formatChange({ before: 833, after: 2235 })).toBe("+1,402");
  expect(formatChange({ before: 900, after: 880 })).toBe("−20");
  expect(formatChange({ before: 900, after: 900 })).toBe("±0");
});

test("formats places", () => {
  expect([1, 2, 3, 4, 11, 12, 13, 21, 102].map(ordinal)).toEqual(
    "1st 2nd 3rd 4th 11th 12th 13th 21st 102nd".split(" "),
  );
});

test("finds links without the punctuation around them", () => {
  expect(splitLinks("Seed (https://example.com/get?id=1). javascript:alert(1)")).toEqual([
    { text: "Seed (" },
    { text: "https://example.com/get?id=1", url: "https://example.com/get?id=1" },
    { text: "). javascript:alert(1)" },
  ]);
  expect(splitLinks("")).toEqual([]);
});
