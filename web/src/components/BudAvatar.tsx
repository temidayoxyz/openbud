import { useState } from "react";
import { Check, Shuffle } from "lucide-react";

const colors = {
  Iris: "#a797ff",
  Lagoon: "#58c6dd",
  Mint: "#64d5b1",
  Pear: "#abd668",
  Honey: "#ffce58",
  Peach: "#ff9f68",
  Coral: "#ff827c",
  Blossom: "#fb99c6",
  Orchid: "#dc94f7",
  Sky: "#80adff",
  Clay: "#cd9c7d",
  Mist: "#b6c5d6",
};
const ink = "#252039";
const dome = "M9 39 Q9 16 32 16 Q55 16 55 39 Q55 55 32 55 Q9 55 9 39Z";
// Stable names are stored in the existing avatar field. Keep paths in the
// 64-unit view box and leave the central eye line clear at y=34.
const shapes: Record<string, string> = {
  Pip: dome,
  Miso: "M10 39 Q8 22 12 9 Q14 5 25 18 Q32 16 39 18 Q52 5 53 11 L55 36 Q57 55 32 55 Q9 55 10 39",
  Taro: "M10 34 Q1 27 5 18 Q12 7 23 18 Q32 15 41 18 Q52 7 59 18 Q63 27 54 34 Q57 55 32 55 Q7 55 10 34",
  Nova: "M27 9 Q32 0 37 9 L43 21 L56 23 Q64 24 58 32 L49 41 L51 54 Q52 61 44 57 L32 51 L20 57 Q12 61 13 54 L15 41 L6 32 Q0 24 8 23 L21 21Z",
  Mochi:
    "M11 34 Q10 18 22 20 Q13 0 22 3 Q30 4 31 19 H34 Q39 0 46 4 Q53 7 43 21 Q55 22 54 37 Q55 55 32 55 Q9 55 11 34",
  Dew: "M8 37 Q10 25 30 5 Q32 3 35 6 Q57 27 56 39 Q55 56 32 56 Q7 56 8 37",
  Orbit:
    "M10 26 Q10 16 21 16 H43 Q54 16 54 26 V29 Q62 28 61 37 Q61 44 54 43 Q54 54 43 54 H21 Q10 54 10 43 Q2 44 3 36 Q3 28 10 29Z",
  Puff: "M14 52 C-3 52 0 31 10 30 Q7 17 21 18 C25 4 45 8 45 21 Q58 18 56 32 C68 35 61 53 51 52Z",
  Fern: "M11 28 Q5 11 20 11 Q29 10 30 20 H34 Q37 8 47 11 Q59 14 53 28 Q69 56 32 56 Q-5 56 11 28",
  Toast:
    "M13 27 C2 21 10 9 23 12 Q32 7 41 12 C56 8 62 24 51 27 L53 48 Q53 55 46 55 H18 Q11 55 11 48Z",
  Lumi: "M9 32 C9 3 55 3 55 32 L57 54 Q57 61 46 53 Q39 62 32 53 Q24 62 18 53 Q6 61 7 54Z",
  Flora:
    "M21 16 Q32 -6 43 16 Q65 11 55 32 Q70 49 47 49 Q42 67 32 55 Q18 65 16 49 Q-5 48 9 32 Q0 11 21 16",
  Pebble: "M6 41 Q9 27 21 16 Q30 8 41 16 Q55 26 58 41 Q62 55 32 55 Q2 55 6 41",
  Kite: "M12 28 L4 16 Q20 10 28 19 H36 Q44 10 60 16 L52 28 Q61 49 32 57 Q3 49 12 28",
  Ripple:
    "M10 38 Q1 33 4 28 L14 30 Q3 16 8 15 L21 21 Q32 13 43 21 L56 15 Q61 16 50 30 L60 28 Q63 33 54 38 Q55 54 32 54 Q9 54 10 38",
  Sol: "M32 4 L40 14 L52 10 L52 23 L62 30 L54 39 L57 50 L44 51 L38 60 L29 55 L18 60 L15 49 L4 46 L10 35 L2 25 L14 21 L15 9 L25 14Z",
  Bean: "M10 31 C11 11 27 3 35 14 C42 22 54 12 57 32 Q63 57 32 56 Q3 56 10 31",
  Sora: "M6 37 Q4 17 27 17 L22 7 Q35 7 37 17 L47 12 L46 21 Q59 24 57 39 Q56 55 32 55 Q6 55 6 37",
  Opal: "M9 25 L21 10 H43 L55 25 V43 L43 55 H21 L9 43Z",
  Clover:
    "M32 17 C25 -1 1 15 13 29 C-5 39 15 62 28 52 Q32 60 36 52 C51 62 68 39 51 29 C63 12 39 0 32 17",
  Fizz: "M13 27 Q1 0 24 18 Q32 0 40 18 Q63 0 51 27 Q66 53 32 56 Q-2 53 13 27",
  Acorn: "M9 30 Q9 12 32 12 Q55 12 55 30 Q55 51 32 58 Q9 51 9 30",
  Echo: "M16 23 Q3 13 3 30 Q1 51 14 46 Q19 56 32 56 Q45 56 50 46 Q63 51 61 30 Q61 13 48 23 Q32 9 16 23",
  Cosmo:
    "M8 27 Q8 18 18 18 H46 Q56 18 56 27 L60 43 Q62 54 47 54 H17 Q2 54 4 43Z",
};
const names = Object.keys(shapes);
export const defaultAvatar = "bud:Pip";
export const defaultColor = colors.Iris;

export function BudAvatar({
  avatarEmoji,
  avatarColor,
  size = 40,
}: {
  avatarEmoji: string;
  avatarColor: string;
  size?: number;
}) {
  const name = avatarEmoji.slice(4);
  const color = /^#[0-9a-f]{6}$/i.test(avatarColor)
    ? avatarColor
    : defaultColor;
  const index = names.indexOf(name);
  if (!avatarEmoji.startsWith("bud:") || index < 0) {
    return (
      <span
        aria-hidden
        className="inline-grid shrink-0 place-items-center rounded-full"
        style={{
          width: size,
          height: size,
          fontSize: size * 0.5,
          backgroundColor: color + "35",
        }}
      >
        {avatarEmoji}
      </span>
    );
  }
  const glasses = index % 6 === 2;
  return (
    <svg
      aria-hidden="true"
      className="shrink-0"
      width={size}
      height={size}
      viewBox="0 0 64 64"
    >
      <rect width="64" height="64" rx="22" fill={color} opacity=".16" />
      <g
        fill={color}
        stroke={ink}
        strokeWidth="2.1"
        strokeLinejoin="round"
        strokeLinecap="round"
      >
        {name === "Pip" && (
          <path d="M32 20 Q12 17 15 6 Q30 3 32 17 Q36 1 49 5 Q49 17 32 18Z" />
        )}
        {name === "Acorn" && <path d="M31 15 Q28 3 37 5 L35 15Z" />}
        {name === "Orbit" && (
          <>
            <path d="M32 17V8" />
            <circle cx="32" cy="7" r="4" />
          </>
        )}
        {name === "Cosmo" && (
          <path d="M21 19L15 8M43 19L49 8" strokeWidth="4" />
        )}
        <path d={shapes[name]} />
        {name === "Acorn" && (
          <path d="M8 24 Q11 10 32 10 Q53 10 56 24Z" fill={ink} />
        )}
        <path
          d="M19 25 Q22 22 26 22"
          stroke="white"
          opacity=".55"
          strokeWidth="3"
        />
        {glasses && (
          <g fill="white" fillOpacity=".45">
            <circle cx="23" cy="35" r="7" />
            <circle cx="41" cy="35" r="7" />
            <path d="M30 35H34" />
          </g>
        )}
        {[23, 41].map((x) =>
          index % 5 === 3 || (x === 41 && index % 5 === 1) ? (
            <path
              key={x}
              d={`M${x - 3} 35q3 -5 6 0`}
              fill="none"
              strokeWidth="2.7"
            />
          ) : (
            <ellipse
              key={x}
              cx={x}
              cy="34"
              rx="2.5"
              ry="3.6"
              fill={ink}
              stroke="none"
            />
          ),
        )}
        {!glasses && (
          <g stroke="none" fill="#ee486a" opacity=".42">
            <ellipse cx="18" cy="40" rx="4" ry="2" />
            <ellipse cx="46" cy="40" rx="4" ry="2" />
          </g>
        )}
        {index % 4 === 0 ? (
          <path d="M28 40H36Q32 49 28 40" fill={ink} />
        ) : (
          <path
            fill="none"
            d={
              index % 4 === 1
                ? "M27 40Q30 44 32 40Q34 44 37 40"
                : "M29 40Q32 44 35 40"
            }
          />
        )}
      </g>
    </svg>
  );
}

interface Choice {
  avatarEmoji: string;
  avatarColor: string;
}
export function AvatarPicker({
  value,
  onChange,
}: {
  value: Choice;
  onChange: (v: Choice) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <div className="flex items-center gap-4">
        <BudAvatar {...value} size={66} />
        <button
          type="button"
          className="text-sm font-semibold text-brand"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open ? "Done" : "Choose avatar"}
        </button>
        <button
          type="button"
          aria-label="Shuffle avatar and color"
          className="rounded-lg bg-shell p-2"
          onClick={() =>
            onChange({
              avatarEmoji:
                "bud:" + names[Math.floor(Math.random() * names.length)],
              avatarColor:
                Object.values(colors)[
                  Math.floor(Math.random() * Object.keys(colors).length)
                ],
            })
          }
        >
          <Shuffle size={16} />
        </button>
      </div>
      {open && (
        <div className="mt-3 rounded-xl border border-black/10 p-3">
          <div
            role="group"
            aria-label="Avatars"
            className="grid grid-cols-6 gap-1 sm:grid-cols-8"
          >
            {names.map((name) => (
              <button
                key={name}
                type="button"
                aria-label={name}
                title={name}
                aria-pressed={value.avatarEmoji === "bud:" + name}
                className="grid place-items-center rounded-xl p-0.5 transition hover:bg-shell aria-pressed:ring-2 aria-pressed:ring-brand"
                onClick={() =>
                  onChange({ ...value, avatarEmoji: "bud:" + name })
                }
              >
                <BudAvatar
                  avatarEmoji={"bud:" + name}
                  avatarColor={value.avatarColor}
                  size={38}
                />
              </button>
            ))}
          </div>
          <div
            role="group"
            aria-label="Colors"
            className="mt-3 grid grid-cols-6 gap-1 border-t border-black/10 pt-3 sm:grid-cols-12"
          >
            {Object.entries(colors).map(([name, color]) => (
              <button
                key={name}
                type="button"
                title={name}
                aria-label={name}
                aria-pressed={color === value.avatarColor}
                className="grid min-h-9 place-items-center"
                onClick={() => onChange({ ...value, avatarColor: color })}
              >
                <span
                  className="grid h-6 w-6 place-items-center rounded-full text-[#252039]"
                  style={{ background: color }}
                >
                  {color === value.avatarColor && <Check size={15} />}
                </span>
              </button>
            ))}
          </div>
          <label>
            Custom emoji
            <input
              maxLength={16}
              value={
                value.avatarEmoji.startsWith("bud:") ? "" : value.avatarEmoji
              }
              onChange={(e) =>
                onChange({
                  ...value,
                  avatarEmoji: e.target.value || defaultAvatar,
                })
              }
            />
          </label>
        </div>
      )}
    </div>
  );
}
