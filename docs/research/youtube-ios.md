# YouTube for iPhone as a reference

[YouTube's iPhone navigation guide](https://support.google.com/youtube/answer/2398242?co=GENIE.Platform%3DiOS&hl=en) describes Home, feeds, Search and personal content. Use those tasks as the reference for the [compact layout](../mobile.md). Keep GPUTube branding and user themes.

The original compact layout shared one tab between anonymous Home and authenticated Subscriptions. The new layout separates recommendations, Shorts and subscriptions. History, playlists and downloads are optional. Group personal destinations under You, preserving disabled tabs and access to settings. Search stays directly accessible. The project has no upload flow.

GPUI virtualizes rows at a fixed height. Change portrait thumbnail width and row height together. The video surface sits above GPUI. The first Lua overlay flickered on hardware, so the Wayland implementation now draws controls on a transparent child surface. Keep double-tap seeking and rotation. The Docker bench exercises pointer input only.


## Shorts and recommendations

[YouTube's iPhone guide to Shorts](https://support.google.com/youtube/answer/12319243?co=GENIE.Platform%3DiOS&hl=en) describes a shelf within Home and a vertical sequence in the player. [YouTube's recommendations guide](https://support.google.com/youtube/answer/16089387?hl=en) distinguishes the two recommendation surfaces. The client requests a seedless reel and follows the sequence continuation under the same account. Public oEmbed metadata supplies labels without changing the order. The current implementation fetches two pages. It keeps a grid for choosing the first Short and supports swiping up to advance.
