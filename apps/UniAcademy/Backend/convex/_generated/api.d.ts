/* eslint-disable */
/**
 * Generated `api` utility.
 *
 * THIS CODE IS AUTOMATICALLY GENERATED.
 *
 * To regenerate, run `npx convex dev`.
 * @module
 */

import type * as academies from "../academies.js";
import type * as auth from "../auth.js";
import type * as columns from "../columns.js";
import type * as devSeed from "../devSeed.js";
import type * as evalTemplates from "../evalTemplates.js";
import type * as evaluations from "../evaluations.js";
import type * as match from "../match.js";
import type * as migrations from "../migrations.js";
import type * as model from "../model.js";
import type * as phones from "../phones.js";
import type * as places from "../places.js";
import type * as players from "../players.js";
import type * as staff from "../staff.js";
import type * as teams from "../teams.js";
import type * as users from "../users.js";

import type {
  ApiFromModules,
  FilterApi,
  FunctionReference,
} from "convex/server";

declare const fullApi: ApiFromModules<{
  academies: typeof academies;
  auth: typeof auth;
  columns: typeof columns;
  devSeed: typeof devSeed;
  evalTemplates: typeof evalTemplates;
  evaluations: typeof evaluations;
  match: typeof match;
  migrations: typeof migrations;
  model: typeof model;
  phones: typeof phones;
  places: typeof places;
  players: typeof players;
  staff: typeof staff;
  teams: typeof teams;
  users: typeof users;
}>;

/**
 * A utility for referencing Convex functions in your app's public API.
 *
 * Usage:
 * ```js
 * const myFunctionReference = api.myModule.myFunction;
 * ```
 */
export declare const api: FilterApi<
  typeof fullApi,
  FunctionReference<any, "public">
>;

/**
 * A utility for referencing Convex functions in your app's internal API.
 *
 * Usage:
 * ```js
 * const myFunctionReference = internal.myModule.myFunction;
 * ```
 */
export declare const internal: FilterApi<
  typeof fullApi,
  FunctionReference<any, "internal">
>;

export declare const components: {
  auth: import("@convex-dev/auth/_generated/component.js").ComponentApi<"auth">;
  authPassword: import("@convex-dev/auth/components/password/_generated/component.js").ComponentApi<"authPassword">;
  authUsername: import("@convex-dev/auth/components/username/_generated/component.js").ComponentApi<"authUsername">;
  authGoogle: import("@convex-dev/auth/components/google/_generated/component.js").ComponentApi<"authGoogle">;
};
