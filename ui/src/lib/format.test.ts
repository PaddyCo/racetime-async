import { expect, test } from "vitest";
import { formatAge, formatTime } from "./format";

test("formats times like a stopwatch", () => {
  expect(formatTime(0)).toBe("0:00:00");
  expect(formatTime(6_984_836)).toBe("1:56:24");
  expect(formatTime(6_984_999, true)).toBe("1:56:24.9");
  expect(formatTime(100 * 3_600_000)).toBe("100:00:00");
});

test("formats ages", () => {
  const day = 86_400_000;
  expect(formatAge(0, day / 2)).toBe("today");
  expect(formatAge(0, day)).toBe("yesterday");
  expect(formatAge(0, 10 * day)).toBe("10 days ago");
  expect(formatAge(0, 100 * day)).toBe("3 months ago");
  expect(formatAge(0, 800 * day)).toBe("2 years ago");
});
