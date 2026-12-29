import { useId } from 'react';
import { loadCorrections, switchCorrection, useCorrections } from '../../hooks/corrections';
import controls from '../../styles/controls.module.css';
import type { Correction } from '../../types/correction';
import announcer from '../Announcer/Announcer.module.css';
import { Switch } from '../Switch/Switch';
import styles from './LectriceWords.module.css';

const Entry = ({ entry: { id, kind, name, explanation, examples, on }, refused }: { entry: Correction; refused: string | null }) => {
  const switchId = useId();
  const textId = useId();
  return (
    <li className={styles.entry}>
      <div className={styles.text}>
        <label htmlFor={switchId} className={styles.name}>{name}</label>
        <div id={textId}>
          <div className={styles.explanation}>{explanation} </div>
          {/* A rule does more than its examples show; words are just these. */}
          <div className={styles.examples}>
            {kind !== 'word' && <span className={styles.explanation}>For example: </span>}
            <div className={styles.cases}>
              {examples.map(({ written, spoken }) => (
                <span key={written}>
                  {written}<span aria-hidden="true" className={styles.arrow}>→</span><span className={announcer.srOnly}> is read as </span>{spoken}<span className={announcer.srOnly}>. </span>
                </span>
              ))}
            </div>
          </div>
        </div>
        {refused !== null && <p className={styles.refused} role="alert">This couldn't be changed. {refused}</p>}
      </div>
      <Switch id={switchId} checked={on} describedBy={textId} onChange={(isOn) => switchCorrection(id, isOn)} />
    </li>
  );
};

/** The list of corrections that comes with the app, with a switch for each entry. A list of the reader's own words would stand above it, never in it. */
export const LectriceWords = () => {
  const { items, hasFailed, refused } = useCorrections();
  const headingId = useId();
  return (
    <section aria-labelledby={headingId}>
      <h3 id={headingId} className={styles.heading}>Words from Lectrice</h3>
      <p className={styles.intro}>These are read in other words than they are written. The page always shows the text of the book. A switch counts from the next sentence on, in every book and in new audiobooks.</p>
      {items !== null && (
        <ul className={styles.list} aria-labelledby={headingId}>
          {items.map((entry) => <Entry key={entry.id} entry={entry} refused={refused?.id === entry.id ? refused.message : null} />)}
        </ul>
      )}
      {items === null && hasFailed && (
        <div className={styles.problem} role="alert">
          <span>The list couldn't be read.</span>
          <button type="button" className={controls.button} onClick={() => void loadCorrections()}>Try again</button>
        </div>
      )}
    </section>
  );
};
