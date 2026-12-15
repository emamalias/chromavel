/**
 * True in development and test-hooks builds: they serve the development routes and the
 * pseudo-locale. A constant, so that production builds drop the code that depends on it.
 */
export const developmentBuild = import.meta.env.DEV || import.meta.env.MODE === "test-hooks";
