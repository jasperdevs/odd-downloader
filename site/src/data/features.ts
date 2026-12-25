import { t, type Key } from "../i18n";

/** Each has an animation with its id as the name, which takes some milliseconds, and a still picture for while it is paused. */
export type Feature = { id: string; ms: number };

const animated = (id: string, ms: number): Feature => ({ id, ms });

export const featureGroups: { name: Key; features: Feature[] }[] = [
  { name: "g.choose", features: [animated("quality", 7140), animated("sound", 7530), animated("part", 5810), animated("list", 5670), animated("many", 5040)] },
  { name: "g.download", features: [animated("queue", 5340), animated("failed", 4770), animated("again", 8140)] },
  { name: "g.yours", features: [animated("files", 5440), animated("sites", 2870), animated("general", 2870), animated("commands", 7540)] },
];

/** All of them, by name. */
export const features = Object.fromEntries(featureGroups.flatMap((group) => group.features).map((feature) => [feature.id, feature]));

export const highlights = ["list", "failed", "part", "sound", "queue"].map((id) => features[id]);

/** How long the slideshow stays on a feature: until its animation is done, and a very short one plays twice. */
export const showFor = ({ ms }: Feature) => (ms < 3500 ? ms * 2 : ms);

/** A feature's title (t) or description (d). */
export const featureText = (feature: Feature, part: "t" | "d") => t(`f.${feature.id}.${part}` as Key);
