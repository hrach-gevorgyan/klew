/*----------------------------------------------------------------------------
  Macro    : %big_n
  Purpose  : Population counts per treatment arm, for the column headers.
  Params   : data=  the population dataset, usually ADSL
             where= the population flag condition
             trtn=  numeric treatment variable
  Example  : %big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01AN);
  ----------------------------------------------------------------------------
  Creates BIGN0, BIGN1, BIGN2 and BIGNT in the calling scope. Every
  percentage in every table divides by one of these, so they are derived once
  per population rather than per table.
  ----------------------------------------------------------------------------*/
%macro big_n(data=, where=1, trtn=TRT01AN);

   %global bign0 bign1 bign2 bignt;

   proc sql noprint;
      select count(distinct usubjid) into :bignt trimmed
      from &data where &where;

      select count(distinct usubjid) into :bign0 trimmed
      from &data where &where and &trtn = 0;

      select count(distinct usubjid) into :bign1 trimmed
      from &data where &where and &trtn = 1;

      select count(distinct usubjid) into :bign2 trimmed
      from &data where &where and &trtn = 2;
   quit;

   %put NOTE: Population N: Pbo=&bign0 10mg=&bign1 20mg=&bign2 Total=&bignt;

%mend big_n;
