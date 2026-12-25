import { LOGO, NAME } from "./shapes";

/** The name in the family's letters. The logo is its O. */
export const Name = () => (
  <svg className="name" viewBox={NAME.box} fill="currentColor" role="img" aria-label="OddDownloader">
    <path className="burst" fillRule="evenodd" d={NAME.burst} />
    <path transform={`translate(${NAME.move} 0)`} d={NAME.rest} />
  </svg>
);

/** An arrow down with rays, in the color of the text around it. */
export default function Logo() {
  return (
    <svg className="logo" viewBox="16 44 480 424" fill="currentColor" aria-hidden="true">
      <path fillRule="evenodd" d={LOGO} />
    </svg>
  );
}
