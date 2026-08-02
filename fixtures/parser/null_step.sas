/* data _null_; writes no dataset. _NULL_ must never become a Dataset entity,
   but the reads and the file write are real. */

data _null_;
   set adam.adsl end=eof;
   retain _n_saf 0;
   if saffl = "Y" then _n_saf + 1;
   if eof then call symputx("nsaf", strip(put(_n_saf, best.)), "G");
run;

data _null_;
   file "/data/study/output/counts.txt";
   put "Safety population: &nsaf";
run;
