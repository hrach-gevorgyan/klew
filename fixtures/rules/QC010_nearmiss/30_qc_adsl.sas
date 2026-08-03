/* NEAR-MISS — genuinely independent. Same spec, reimplemented in SQL by
   someone who did not start from the other file. This is what double
   programming is supposed to look like, and accusing it would make the check
   worse than useless. */
proc sql;
   create table qc.adsl as
   select USUBJID,
          AGE,
          case when AGE < 18 then "<18"
               when AGE < 65 then "18-64"
               else ">=65"
          end as AGEGR1 length=16,
          case when TRT01P is not null then "Y" else "N" end as SAFFL length=1,
          case when RANDFL = "Y" then "Y" else "N" end as ITTFL length=1,
          TRT01P
     from sdtm.dm;
quit;

proc compare base=adam.adsl compare=qc.adsl listall;
run;
