/* FMT002 — a format applied that no PROC FORMAT in this project defines. It
   comes from a site-wide catalog, which is normal; the point is that the
   dependency is stated rather than invisible. */
data work.listing;
   set sdtm.dm;
   format race $racecd. country $ctryf.;
run;
