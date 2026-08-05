/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_09_labshift.sas
  Purpose  : Table 14.3.9 - Shift from Baseline in Laboratory Toxicity Grade
  Inputs   : ADAM.ADLB, ADAM.ADSL
  Output   : output/t_14_3_09_labshift.rtf
  Author   : Statistical Programming
  Created  : 2023-10-16
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adlb, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

/* The shift grid needs a blank for every cell with no subjects, which SAS
   writes a NOTE about on every one of the 240 cells. The log was 40 MB and
   the reviewer could not find the real notes in it, so it goes to a file. */
proc printto log = "&root/logs/labshift_detail.log" new;
run;

/* This table prints a dot for a missing cell rather than a blank, which is
   what the shell specifies for shift tables. */
options missing = ' ';

proc sort data = adam.adlb out = work.shift
     (where = (SAFFL = "Y" and not missing(BTOXGRH) and not missing(ATOXGRH)));
   by TRT01PN PARAMCD BTOXGRH ATOXGRH;
run;

data work.graded;
   set work.shift;
   length SHIFTCAT $20 SEVERITY $20;

   /* CTCAE shift categories, read straight off the shell. */
   if BTOXGRH = 0 then do;
      if ATOXGRH = 0 then SHIFTCAT = "Normal to Normal";
      else do;
         if ATOXGRH = 1 then do;
            SHIFTCAT = "Normal to Grade 1";
            if PARAMCD in ("ALT", "AST", "BILI") then do;
               if AVAL > 3 * ANRHI then do;
                  if not missing(BASE) and BASE > 0 then do;
                     if AVAL / BASE > 2 then SEVERITY = "Marked increase";
                     else SEVERITY = "Increase";
                  end;
                  else SEVERITY = "Increase";
               end;
               else SEVERITY = "Within expected";
            end;
            else SEVERITY = "Not graded";
         end;
         else if ATOXGRH = 2 then SHIFTCAT = "Normal to Grade 2";
         else SHIFTCAT = "Normal to Grade 3 or 4";
      end;
   end;
   else do;
      if ATOXGRH > BTOXGRH then SHIFTCAT = "Worsened";
      else if ATOXGRH < BTOXGRH then SHIFTCAT = "Improved";
      else SHIFTCAT = "No change";
   end;
run;

proc freq data = work.graded noprint;
   tables TRT01PN * PARAMCD * SHIFTCAT / out = work.f (drop = percent);
run;

data work.res;
   set work.f;
   length ROWLABEL $60 RESULT $16 SITEGRP $20;
   ROWLABEL = catx(" - ", PARAMCD, SHIFTCAT);
   %pct(n=count, big_n=&bignt, out=RESULT);
   GRPORD = 1;
   /* Site grouping comes from the site catalogue maintained by data
      management, which is not part of this study's format library. */
   format SITEGRP $sitegrp.;
run;

%make_table(data=work.res, out=t_14_3_09_labshift, num=14.3.9,
            title1=Shift from Baseline in Laboratory Toxicity Grade,
            pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
