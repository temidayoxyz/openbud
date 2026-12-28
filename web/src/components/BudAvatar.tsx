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
const names = [
  "Pip",
  "Miso",
  "Taro",
  "Nova",
  "Mochi",
  "Dew",
  "Orbit",
  "Puff",
  "Fern",
  "Toast",
  "Lumi",
  "Flora",
  "Pebble",
  "Kite",
  "Ripple",
  "Sol",
  "Bean",
  "Sora",
  "Opal",
  "Clover",
  "Fizz",
  "Acorn",
  "Echo",
  "Cosmo",
];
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
  const hues = [0, -63, -95, -158, 161, 133, 106, 76, 38, -35, 127, -33];
  const swatch = Object.values(colors).indexOf(color.toLowerCase());
  const filter =
    swatch < 0
      ? undefined
      : "hue-rotate(" +
        hues[swatch] +
        "deg) saturate(" +
        (swatch === 11 ? 0.2 : swatch === 10 ? 0.48 : 1) +
        ") brightness(" +
        ([1, 1.14, 1.12, 1.23, 1.4, 1.25, 1.13, 1.15, 1.05, 1.12, 1.15, 1.18][
          swatch
        ] ?? 1) +
        ")";
  return (
    <img
      className="bud-art"
      src={"/buds/" + name + ".webp"}
      alt=""
      aria-hidden
      width={size}
      height={size}
      style={{ filter, width: size, height: size }}
    />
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
