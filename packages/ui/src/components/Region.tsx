// Region (SPEC-EDT-010 FR-7, FR-12): a landmark of the application's layout, registered
// with React Aria's landmark navigation, so that F6 and Shift+F6 move between regions in
// document order and skip regions that are not rendered or are hidden behind a modal.
// Arriving in a region returns focus to where it last was
// there; otherwise it goes to the region's first focusable element, or to the region
// itself when it has none.

import { type CSSProperties, type ReactNode, type Ref, useCallback } from "react";
import { type AriaLandmarkRole, useLandmark, useObjectRef } from "react-aria";

const ELEMENTS = {
  banner: "header",
  main: "main",
  complementary: "aside",
  contentinfo: "footer",
  region: "section",
} as const;

export type RegionRole = keyof typeof ELEMENTS & AriaLandmarkRole;

export interface RegionProps {
  role: RegionRole;
  /** The region's accessible name; from the catalog. */
  label: string;
  /** Layout belongs to the screen, so a region takes its class name. */
  className?: string | undefined;
  /** A size the screen computes, such as a resized panel's width. */
  style?: CSSProperties | undefined;
  /** For a region that is itself the control, such as the canvas host. */
  tabIndex?: number;
  /** Draws the region in the dark theme whatever the page's theme (tokens.css). */
  scheme?: "dark";
  ref?: Ref<HTMLElement>;
  children?: ReactNode;
}

const FOCUSABLE =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** Focuses `region`'s first focusable element, or the region itself when it has none. */
export function focusRegion(region: HTMLElement) {
  const target = region.matches(FOCUSABLE) ? region : region.querySelector<HTMLElement>(FOCUSABLE);
  if (target !== null) {
    target.focus();
    return;
  }
  if (!region.hasAttribute("tabindex")) region.tabIndex = -1;
  region.focus();
}

export function Region({
  role,
  label,
  className,
  style,
  tabIndex,
  scheme,
  ref,
  children,
}: RegionProps) {
  const objectRef = useObjectRef(ref);
  const focus = useCallback(() => {
    if (objectRef.current !== null) focusRegion(objectRef.current);
  }, [objectRef]);
  const { landmarkProps } = useLandmark({ role, "aria-label": label, focus }, objectRef);
  const Element = ELEMENTS[role];
  return (
    <Element
      {...landmarkProps}
      ref={objectRef}
      className={className}
      style={style}
      {...(tabIndex === undefined ? {} : { tabIndex })}
      {...(scheme === undefined ? {} : { "data-scheme": scheme })}
    >
      {children}
    </Element>
  );
}
