import movieIcon from '../assets/icons/vista-movie.png'
import { useSoundSetting } from '../lib/soundSetting'

export default function SoundControl() {
  const [enabled, setEnabled] = useSoundSetting()

  return (
    <label className="theme-control">
      <img src={movieIcon} alt="" aria-hidden="true" />
      <span>Interface sounds</span>
      <select
        value={enabled ? 'on' : 'off'}
        onChange={(event) => setEnabled(event.target.value === 'on')}
      >
        <option value="on">On</option>
        <option value="off">Off</option>
      </select>
    </label>
  )
}
