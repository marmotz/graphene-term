import { defineRouteMiddleware } from '@astrojs/starlight/route-data';
import { shareTitle } from './title.mjs';

export const onRequest = defineRouteMiddleware((context) => {
  shareTitle(context.locals.starlightRoute.head);
});
