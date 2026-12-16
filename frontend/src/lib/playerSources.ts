import lobbyTime from '../assets/music/lobby-time.mp3'
import crinolineDreams from '../assets/music/crinoline-dreams.mp3'
import chill from '../assets/music/chill.mp3'
import localForecast from '../assets/music/local-forecast.mp3'
import airportLounge from '../assets/music/airport-lounge.mp3'
import inspired from '../assets/music/inspired.mp3'
import vibingOverVenus from '../assets/music/vibing-over-venus.mp3'
import smoothLovin from '../assets/music/smooth-lovin.mp3'
import pamgaea from '../assets/music/pamgaea.mp3'
import pastSadness from '../assets/music/past-sadness.mp3'
import backedVibesClean from '../assets/music/backed-vibes-clean.mp3'
import tropicalBeach from '../assets/sounds/ambience.mp3'

// Bundled audio for the tracks in player.ts, keyed by track id. A missing
// import is a build error, so the map cannot drift silently.
export const TRACK_SOURCES: Record<string, string> = {
  'lobby-time': lobbyTime,
  'crinoline-dreams': crinolineDreams,
  chill,
  'local-forecast': localForecast,
  'airport-lounge': airportLounge,
  inspired,
  'vibing-over-venus': vibingOverVenus,
  'smooth-lovin': smoothLovin,
  pamgaea,
  'past-sadness': pastSadness,
  'backed-vibes-clean': backedVibesClean,
  'tropical-beach': tropicalBeach,
}
