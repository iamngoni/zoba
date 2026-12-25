//
//  Zoba
//  start.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Where the next page begins for whoever goes through the site with the
// keyboard or has it read out. Without this they would stay on a link that is
// gone.

/** Goes to the start of the page, without moving what is seen. */
export function toStart(): void {
  const main = document.getElementById("main");
  if (!main) return;
  main.tabIndex = -1;
  main.focus({ preventScroll: true });
}
