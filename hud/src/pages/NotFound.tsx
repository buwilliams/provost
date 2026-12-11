// What is drawn where there is nothing to draw: an address the HUD does not know,
// a thing the kernel does not have, or a page that is not built yet. The frame still holds.

import { ApiError, read } from "../api";
import type { Frame, Place } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import type { Route } from "../router";

interface Nothing {
  frame: Frame;
  /** The kernel's own words, when a read was refused. */
  said?: string;
  /** False when the read failed for another reason than that nothing is there. */
  missing?: boolean;
}

/** The frame of the Product named in the address when there is one, else the glance's. */
async function frameFor(route: Route): Promise<Nothing> {
  if (route.product !== null) {
    try {
      return { frame: (await read<Place>("place", { product: route.product, line: route.line })).frame };
    } catch (error) {
      if (!(error instanceof ApiError) || error.code !== "not_found") throw error;
    }
  }
  return { frame: (await read<Place>("place")).frame };
}

function View(props: PageProps<Nothing>) {
  const known = props.route.name !== "notfound";
  const up = props.data.frame.path[props.data.frame.path.length - 1];
  const failed = props.data.missing === false;
  return (
    <>
      <div class="hd">
        <div>
          <div class="kind">{failed ? "Not read" : known ? "Not built yet" : "Not found"}</div>
          <h1>{failed ? "This could not be read." : known ? "This page is not built yet." : "Nothing is at this address."}</h1>
          {props.data.said !== undefined && <p class="one said">{props.data.said}</p>}
          <p class="one">{props.route.address}</p>
        </div>
      </div>
      {failed && (
        <p class="fine">
          <button class="go" type="button" onClick={props.again}>
            Read it again
          </button>
        </p>
      )}
      {up && (
        <p class="fine">
          <a class="go" href={up.href}>
            Back to {up.name}
          </a>
        </p>
      )}
    </>
  );
}

export const page: PageDef<Nothing> = {
  read: frameFor,
  frame: (data) => data.frame,
  View,
};
