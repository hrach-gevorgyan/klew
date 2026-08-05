/*----------------------------------------------------------------------------
  Macro    : %tox_grade
  Purpose  : CTCAE v5 toxicity grade for the chemistry and haematology parameters in SAP table 5.
  Params   : param=   PARAMCD on the record
             aval=    the analysis value
             anrlo=   lower limit of normal
             anrhi=   upper limit of normal
             gradelo= low-direction grade to create
             gradehi= high-direction grade to create
  Example  : %tox_grade(param=PARAMCD, aval=AVAL, anrlo=ANRLO, anrhi=ANRHI, gradelo=ATOXGRL, gradehi=ATOXGRH);
  ----------------------------------------------------------------------------
  Written as one nested pass because the criteria are expressed that way in
  the CTCAE table and a reviewer checks them side by side with it. It is the
  most deeply nested code in the study and it is that way on purpose.

  Grades are direction-specific: a low potassium and a high potassium are
  different toxicities and are never collapsed into one grade.
  ----------------------------------------------------------------------------*/
%macro tox_grade(param=, aval=, anrlo=, anrhi=, gradelo=, gradehi=);

   &gradelo = .;
   &gradehi = .;

   if not missing(&aval) then do;
      select (upcase(&param));

         when ("ALT", "AST") do;
            if not missing(&anrhi) then do;
               if &aval > 20 * &anrhi then &gradehi = 4;
               else if &aval > 5 * &anrhi then &gradehi = 3;
               else if &aval > 3 * &anrhi then &gradehi = 2;
               else if &aval > &anrhi then &gradehi = 1;
               else &gradehi = 0;
            end;
         end;

         when ("BILI") do;
            if not missing(&anrhi) then do;
               if &aval > 10 * &anrhi then &gradehi = 4;
               else if &aval > 3 * &anrhi then &gradehi = 3;
               else if &aval > 1.5 * &anrhi then &gradehi = 2;
               else if &aval > &anrhi then &gradehi = 1;
               else &gradehi = 0;
            end;
         end;

         when ("CREAT") do;
            if not missing(&anrhi) then do;
               if &aval > 6 * &anrhi then &gradehi = 4;
               else if &aval > 3 * &anrhi then &gradehi = 3;
               else if &aval > 1.5 * &anrhi then &gradehi = 2;
               else if &aval > &anrhi then &gradehi = 1;
               else &gradehi = 0;
            end;
         end;

         when ("K") do;
            /* Potassium is graded in both directions. */
            if &aval > 7.0 then &gradehi = 4;
            else if &aval > 6.0 then &gradehi = 3;
            else if not missing(&anrhi) and &aval > &anrhi then &gradehi = 1;
            else &gradehi = 0;

            if &aval < 2.5 then &gradelo = 4;
            else if &aval < 3.0 then &gradelo = 3;
            else if not missing(&anrlo) and &aval < &anrlo then &gradelo = 1;
            else &gradelo = 0;
         end;

         when ("NA") do;
            if &aval > 160 then &gradehi = 4;
            else if &aval > 155 then &gradehi = 3;
            else if &aval > 150 then &gradehi = 2;
            else if not missing(&anrhi) and &aval > &anrhi then &gradehi = 1;
            else &gradehi = 0;

            if &aval < 120 then &gradelo = 4;
            else if &aval < 130 then &gradelo = 3;
            else if not missing(&anrlo) and &aval < &anrlo then &gradelo = 1;
            else &gradelo = 0;
         end;

         when ("HGB") do;
            if &aval < 65 then &gradelo = 4;
            else if &aval < 80 then &gradelo = 3;
            else if &aval < 100 then &gradelo = 2;
            else if not missing(&anrlo) and &aval < &anrlo then &gradelo = 1;
            else &gradelo = 0;
         end;

         when ("PLAT") do;
            if &aval < 25 then &gradelo = 4;
            else if &aval < 50 then &gradelo = 3;
            else if &aval < 75 then &gradelo = 2;
            else if not missing(&anrlo) and &aval < &anrlo then &gradelo = 1;
            else &gradelo = 0;
         end;

         when ("WBC") do;
            if &aval < 1.0 then &gradelo = 4;
            else if &aval < 2.0 then &gradelo = 3;
            else if &aval < 3.0 then &gradelo = 2;
            else if not missing(&anrlo) and &aval < &anrlo then &gradelo = 1;
            else &gradelo = 0;
         end;

         otherwise do;
            /* Not a graded parameter. Both grades stay missing, which is
               different from grade 0 and must not be collapsed into it. */
            &gradelo = .;
            &gradehi = .;
         end;

      end;
   end;

%mend tox_grade;
